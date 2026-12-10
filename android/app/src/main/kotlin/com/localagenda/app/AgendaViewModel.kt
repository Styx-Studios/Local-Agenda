package com.localagenda.app

import android.app.Application
import android.content.Context
import android.net.Uri
import android.util.Log
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.localagenda.app.alarm.Health
import com.localagenda.app.alarm.HealthState
import com.localagenda.app.alarm.ReminderStore
import com.localagenda.app.alarm.Scheduler
import com.localagenda.app.logic.withRing
import com.localagenda.app.mirror.OpenedCalendar
import com.localagenda.app.mirror.SystemMirror
import com.localagenda.app.mirror.mirrorAfterRead
import com.localagenda.app.alarm.collectSources
import com.localagenda.app.data.CalendarRef
import com.localagenda.app.data.CalendarStore
import com.localagenda.app.ffi.AgendaCalendar
import com.localagenda.app.ffi.ItemRec
import com.localagenda.app.ffi.LoadedRec
import com.localagenda.app.ffi.isKnownZone
import com.localagenda.app.logic.EventDraft
import com.localagenda.app.logic.Occ
import com.localagenda.app.logic.ReminderSource
import com.localagenda.app.logic.taskSources
import com.localagenda.app.widget.NextUpdater
import com.localagenda.app.widget.WidgetCal
import com.localagenda.app.logic.planReminders
import com.localagenda.app.logic.TaskDraft
import com.localagenda.app.logic.ViewMode
import com.localagenda.app.logic.rangeFor
import com.localagenda.app.logic.shift
import com.localagenda.app.logic.wireInstant
import java.time.DayOfWeek
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.ZoneId
import java.time.temporal.WeekFields
import java.util.Locale
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/** The zone the core lays times out for: the device zone when the core knows it, else UTC. */
fun deviceZone(): ZoneId = ZoneId.systemDefault().let { if (isKnownZone(it.id)) it else ZoneId.of("UTC") }

private const val TAG = "AgendaViewModel"

/**
 * Holds the calendars, what the views show and the screen on top. All reads and writes of the
 * Rust core run off the main thread, one at a time (a mutex): the core keeps one open calendar
 * per folder and the SAF listing cache is not for two callers at once.
 */
class AgendaViewModel(app: Application) : AndroidViewModel(app) {
    private val context: Context get() = getApplication()
    private val store = CalendarStore(app.getSharedPreferences("agenda", Context.MODE_PRIVATE))
    private val mutex = Mutex()

    /** The in-app updater (off by default); its own state, apart from the calendars. */
    val updater = com.localagenda.app.update.UpdateController(app, app.getSharedPreferences("agenda", Context.MODE_PRIVATE), viewModelScope)

    private val zone: ZoneId = deviceZone()
    private val weekStart: DayOfWeek = WeekFields.of(Locale.getDefault()).firstDayOfWeek

    /** Open calendars by key; only touched under the mutex. */
    private val sessions = HashMap<String, AgendaCalendar>()

    /** What the last load found, by calendar key; replaced as a whole so the UI thread can read it. */
    @Volatile
    private var loaded: Map<String, LoadedRec> = emptyMap()

    private val _state = MutableStateFlow(initialState())
    val state: StateFlow<MainState> = _state.asStateFlow()

    private val _screen = MutableStateFlow<Screen>(Screen.Main)
    val screen: StateFlow<Screen> = _screen.asStateFlow()

    private val _trash = MutableStateFlow(TrashState())
    val trash: StateFlow<TrashState> = _trash.asStateFlow()

    private val _conflicts = MutableStateFlow(ConflictsState())
    val conflicts: StateFlow<ConflictsState> = _conflicts.asStateFlow()

    private val _messages = Channel<Msg>(Channel.BUFFERED)
    val messages = _messages.receiveAsFlow()

    init {
        // An update installed by the in-app updater restarts the app: say once what is running now.
        updater.takeInstalledVersion()?.let { _messages.trySend(Msg(R.string.update_done_notice, listOf(it))) }
    }

    val zoneId: ZoneId get() = zone
    val firstDayOfWeek: DayOfWeek get() = weekStart

    private fun initialState(): MainState {
        val refs = store.calendars()
        val saved = store.selected
        val selected = when {
            saved == CalendarStore.ALL -> CalendarStore.ALL
            saved != null && refs.any { it.key == saved } -> saved
            else -> refs.firstOrNull()?.key ?: CalendarStore.ALL
        }
        val entries = refs.map { CalendarEntry(it, it.name, it.color, null, false, 0, 0) }
        return MainState(calendars = entries, selected = selected, mode = store.mode, theme = store.theme, loading = refs.isNotEmpty(), loadedOnce = refs.isEmpty())
    }

    // ── Navigation inside the main screen ────────────────────────────────────────────────────────

    fun select(key: String) {
        store.selected = key
        _state.value = _state.value.copy(selected = key)
        refreshView()
        op { refreshWidget() }
    }

    fun setMode(mode: ViewMode) {
        store.mode = mode
        _state.value = _state.value.copy(mode = mode, tab = Tab.CALENDAR)
        refreshView()
    }

    fun setTab(tab: Tab) {
        _state.value = _state.value.copy(tab = tab)
    }

    fun goToday() {
        _state.value = _state.value.copy(anchor = LocalDate.now(zone))
        refreshView()
    }

    fun step(steps: Int) {
        val s = _state.value
        _state.value = s.copy(anchor = shift(s.mode, s.anchor, steps))
        refreshView()
    }

    /** Show [day] in [mode] (a tap on a day of the month grid). */
    fun openDay(day: LocalDate, mode: ViewMode = ViewMode.DAY) {
        store.mode = mode
        _state.value = _state.value.copy(anchor = day, mode = mode, tab = Tab.CALENDAR)
        refreshView()
    }

    fun setTheme(theme: String) {
        store.theme = theme
        _state.value = _state.value.copy(theme = theme)
    }

    fun show(screen: Screen) {
        _screen.value = screen
        when (screen) {
            is Screen.Trash -> loadTrash(screen.calendar)
            is Screen.Conflicts -> loadConflicts(screen.calendar)
            else -> Unit
        }
    }

    fun back() {
        _screen.value = Screen.Main
    }

    // ── Reading ──────────────────────────────────────────────────────────────────────────────────

    /** Read every calendar folder again (on open, on coming back, after a change). */
    fun reload() = op { loadAll(); recompute() }

    private fun refreshView() = op { recompute() }

    private fun loadAll() {
        val refs = store.calendars()
        val entries = ArrayList<CalendarEntry>()
        val results = HashMap<String, LoadedRec>()
        val seen = HashSet<String>()
        for (ref in refs) {
            seen += ref.key
            if (!CalendarSource.hasGrant(context, ref.tree)) {
                sessions.remove(ref.key)
                entries += CalendarEntry(ref, ref.name, ref.color, context.getString(R.string.error_no_permission), needsPick = true, warnings = 0, conflicts = 0)
                continue
            }
            try {
                val cal = CalendarSource.open(context, ref)
                val rec = cal.load()
                val info = cal.info()
                sessions[ref.key] = cal
                results[ref.key] = rec
                val fresh = ref.copy(name = info.name, color = info.color)
                val status = if (info.subscriptionUrl != null) cal.subscriptionStatus() else null
                entries += CalendarEntry(
                    fresh, info.name, info.color, null, false, rec.warnings.size, rec.conflicts.size, rec.items.size,
                    readOnly = info.readOnly, subscriptionUrl = info.subscriptionUrl, lastUpdated = status?.lastSuccess, lastError = status?.lastError,
                )
            } catch (e: Exception) {
                if (e is CancellationException) throw e
                Log.e(TAG, "cannot read ${ref.name}", e)
                sessions.remove(ref.key)
                entries += CalendarEntry(ref, ref.name, ref.color, describe(e), needsPick = e is SecurityException, warnings = 0, conflicts = 0)
            }
        }
        sessions.keys.retainAll(seen)
        loaded = results
        // Keep the names and colors for the next start, even of calendars that failed this time.
        store.saveCalendars(entries.map { it.ref })
        _state.value = _state.value.copy(calendars = entries)
        reschedule(entries, results)
        mirror()
    }

    /** Bring the copy in the system calendar up to date from what was just read (when it is on). Under the mutex. */
    private fun mirror() {
        val opened = loaded.mapNotNull { (key, rec) -> sessions[key]?.let { key to OpenedCalendar(it, rec.items) } }.toMap()
        mirrorAfterRead(context, store, _state.value.calendars.map { it.ref }, opened, zone.id, System.currentTimeMillis())
    }

    // ── The copy in the system calendar ──────────────────────────────────────────────────────────

    private val _mirror = MutableStateFlow(MirrorUi(store.mirrorOn, store.mirrorSkipped))
    val mirrorUi: StateFlow<MirrorUi> = _mirror.asStateFlow()

    /**
     * Turn the copy on (the activity already holds the calendar permission) or off; off removes the
     * account and everything it put in the system calendar.
     */
    fun setMirror(on: Boolean) {
        _mirror.value = _mirror.value.copy(on = on)
        op {
            store.mirrorOn = on
            if (on) mirror() else SystemMirror.clear(context)
        }
    }

    /** Leave one calendar out of the copy, or take it back in. */
    fun setMirrored(key: String, mirrored: Boolean) {
        val skipped = if (mirrored) _mirror.value.skipped - key else _mirror.value.skipped + key
        _mirror.value = _mirror.value.copy(skipped = skipped)
        op {
            store.mirrorSkipped = skipped
            mirror()
        }
    }

    /** Plan the reminders of the next days from what was just read and hand them to the alarm chain. */
    private fun reschedule(entries: List<CalendarEntry>, results: Map<String, LoadedRec>) {
        try {
            val ring = ReminderStore(context).ringCalendars()
            val now = System.currentTimeMillis()
            val sources = ArrayList<ReminderSource>()
            for (e in entries) {
                val cal = sessions[e.key] ?: continue
                val rec = results[e.key] ?: continue
                sources += collectSources(cal, rec.items, e.key, e.name, e.key in ring, zone.id, now)
                // A task falls due like an event starts: same planner, same notification.
                sources += taskSources(rec.items.mapNotNull { (it as? ItemRec.Task)?.task }, e.key, e.name, e.key in ring, zone)
            }
            Scheduler.update(context, planReminders(sources, now))
            refreshWidget()
        } catch (e: Exception) {
            if (e is CancellationException) throw e
            // The views still work; the health screen shows reminders that did not arrive.
            Log.e(TAG, "cannot plan the reminders", e)
        }
    }

    /** Redraw the home-screen widget from the calendars that are open now (the one shown, or all). Under the mutex. */
    private fun refreshWidget() {
        val cals = _state.value.calendars.mapNotNull { e -> sessions[e.key]?.let { WidgetCal(e.key, e.shownColor, it) } }
        NextUpdater.refresh(context, cals, store.selected)
    }

    /** The user switched "ring as alarm" for a calendar: plan again with the new setting. */
    fun setRing(key: String, ring: Boolean) {
        // The switch follows at once; the store and the plan catch up under the mutex.
        _health.value = _health.value.copy(ringCalendars = withRing(_health.value.ringCalendars, key, ring))
        saveRing(key, ring)
    }

    private fun saveRing(key: String, ring: Boolean) = op {
        ReminderStore(context).setRing(key, ring)
        reschedule(_state.value.calendars, loaded)
    }

    // ── Reminder health ──────────────────────────────────────────────────────────────────────────

    private val _health = MutableStateFlow(Health.read(app))
    val health: StateFlow<HealthState> = _health.asStateFlow()

    fun refreshHealth() {
        viewModelScope.launch(Dispatchers.IO) { _health.value = Health.read(context) }
    }

    fun clearLate() {
        viewModelScope.launch(Dispatchers.IO) {
            ReminderStore(context).clearLate()
            _health.value = Health.read(context)
        }
    }

    /** A reminder or an alarm in one minute, to check that it reaches the user. */
    fun scheduleTest(ring: Boolean) {
        viewModelScope.launch(Dispatchers.IO) {
            Scheduler.scheduleTest(context, ring)
            _messages.trySend(Msg(R.string.health_test_scheduled))
        }
    }

    /** A notification was tapped: show the event. The folders are read first so it is the current one. */
    fun openEvent(calendar: String, uid: String) = op {
        loadAll()
        recompute()
        val event = loaded[calendar]?.items?.firstNotNullOfOrNull { (it as? ItemRec.Event)?.event?.takeIf { e -> e.uid == uid } }
        if (event == null) {
            // A task reminder opens its task.
            val task = loaded[calendar]?.items?.firstNotNullOfOrNull { (it as? ItemRec.Task)?.task?.takeIf { t -> t.uid == uid } } ?: return@op
            _screen.value = Screen.EditTask(TaskDraft.from(task, calendar, zone), calendar)
            return@op
        }
        _screen.value = Screen.EditEvent(EventDraft.from(event, calendar, zone), calendar, event.recurrence != null, _state.value.isReadOnly(calendar))
    }

    private fun recompute() {
        val s = _state.value
        val keys = if (s.selected == CalendarStore.ALL) s.calendars.filter { it.available }.map { it.key } else listOf(s.selected)
        val range = rangeFor(s.mode, s.anchor, weekStart)
        val from = range.start.atStartOfDay(zone).toInstant().toString()
        val to = range.endExclusive.atStartOfDay(zone).toInstant().toString()
        val occurrences = ArrayList<Occ>()
        val tasks = ArrayList<TaskItem>()
        var note: String? = null
        for (key in keys) {
            val cal = sessions[key] ?: continue
            try {
                val found = cal.eventsBetween(from, to, zone.id)
                found.occurrences.mapTo(occurrences) { Occ(key, it) }
                if (found.truncated) note = context.getString(R.string.note_truncated)
                found.warning?.let { note = it }
                cal.tasks(true, zone.id).mapTo(tasks) { TaskItem(key, it) }
            } catch (e: Exception) {
                if (e is CancellationException) throw e
                Log.e(TAG, "cannot expand $key", e)
                report(e)
            }
        }
        tasks.sortWith(compareBy<TaskItem>({ it.rec.done }, { it.rec.due == null }, { it.rec.due.orEmpty() }, { it.rec.title.lowercase() }))
        _state.value = _state.value.copy(occurrences = occurrences, tasks = tasks, note = note, loading = false, loadedOnce = true)
    }

    // ── Calendars ────────────────────────────────────────────────────────────────────────────────

    /** The user picked a folder as a calendar (the grant is taken by the activity). */
    fun addCalendar(tree: Uri) = op {
        val ref = CalendarSource.refOf(context, tree)
        val refs = store.calendars()
        if (refs.none { it.key == ref.key }) store.saveCalendars(refs + ref)
        select0(ref.key)
        loadAll()
        recompute()
    }

    /** A new calendar folder named [name] inside the picked folder. */
    fun createCalendar(parent: Uri, name: String, color: String?) = op {
        val ref = CalendarSource.create(context, parent, name.trim(), color)
        store.saveCalendars(store.calendars() + ref)
        select0(ref.key)
        loadAll()
        recompute()
    }

    /** Take a calendar off the list; its files are not touched. */
    fun removeCalendar(key: String) = op {
        store.saveCalendars(store.calendars().filter { it.key != key })
        if (_state.value.selected == key) select0(store.calendars().firstOrNull()?.key ?: CalendarStore.ALL)
        loadAll()
        recompute()
    }

    /** The grant of [key] is gone: the user picked the folder again. */
    fun repick(key: String, tree: Uri) = op {
        val fresh = CalendarSource.refOf(context, tree)
        store.saveCalendars(store.calendars().map { if (it.key == key) fresh else it })
        if (_state.value.selected == key) select0(fresh.key)
        loadAll()
        recompute()
    }

    fun updateCalendar(key: String, name: String, color: String?) = op {
        cal(key).setInfo(name.trim(), color)
        loadAll()
        recompute()
    }

    /** Mark a calendar read-only, or writable again (a subscription stays read-only). */
    fun setReadOnly(key: String, readOnly: Boolean) = op {
        cal(key).setReadOnly(readOnly)
        loadAll()
        recompute()
    }

    /** A new calendar subscribed to [url], in a folder made inside the picked [parent]; filled by a first refresh. */
    fun subscribe(parent: Uri, name: String, color: String?, url: String, refreshMinutes: UInt) = op {
        val ref = CalendarSource.createSubscription(context, parent, name.trim(), color, url, refreshMinutes)
        store.saveCalendars(store.calendars() + ref)
        select0(ref.key)
        loadAll()
        recompute()
        refreshNow(ref.key, quiet = true)
    }

    /**
     * Fetch a subscription now, off the calendar lock (a slow server must not hold the app), then read it again.
     * [quiet]: a failure is noted in the folder only (the panel shows it), not in a message.
     */
    fun refreshNow(key: String, quiet: Boolean = false) {
        viewModelScope.launch(Dispatchers.IO) {
            val failures = com.localagenda.app.work.Subscriptions.refresh(context, force = true, only = setOf(key))
            if (!quiet) failures.firstOrNull()?.let { _messages.trySend(Msg(R.string.msg_error, listOf(it))) }
            reload()
        }
    }

    private fun select0(key: String) {
        store.selected = key
        _state.value = _state.value.copy(selected = key)
    }

    // ── Editing ──────────────────────────────────────────────────────────────────────────────────

    /** The calendar a new item goes into: the selected one, else the first that can be written (never a read-only one). */
    private fun targetCalendar(): String? {
        val s = _state.value
        val usable = s.calendars.filter { it.writable }
        return usable.firstOrNull { it.key == s.selected }?.key ?: usable.firstOrNull()?.key
    }

    /** Why no new item can be made: no calendar at all, or only read-only ones. */
    private fun noTarget() = report(if (_state.value.calendars.any { it.available }) R.string.msg_all_read_only else R.string.msg_no_calendar)

    fun newEvent(day: LocalDate? = null) {
        val target = targetCalendar() ?: return noTarget()
        val s = _state.value
        val base = day ?: if (s.mode == ViewMode.MONTH) LocalDate.now(zone) else s.anchor
        _screen.value = Screen.EditEvent(EventDraft.new(base, LocalDateTime.now(zone), target, zone), null, false)
    }

    /** A new event started by a long press on the time grid: at [time] on [day]. */
    fun newEventAt(day: LocalDate, time: LocalTime) {
        val target = targetCalendar() ?: return noTarget()
        _screen.value = Screen.EditEvent(EventDraft.at(day, time, target, zone), null, false)
    }

    fun newTask() {
        val target = targetCalendar() ?: return noTarget()
        _screen.value = Screen.EditTask(TaskDraft.new(target), null)
    }

    /** Open the event behind a tapped occurrence (an edit changes the whole series). */
    fun openOccurrence(o: Occ) {
        val item = loaded[o.calendar]?.items?.firstNotNullOfOrNull { (it as? ItemRec.Event)?.event?.takeIf { e -> e.uid == o.rec.uid } }
        if (item == null) return report(R.string.msg_not_found)
        _screen.value = Screen.EditEvent(EventDraft.from(item, o.calendar, zone), o.calendar, item.recurrence != null, _state.value.isReadOnly(o.calendar))
    }

    fun openTask(t: TaskItem) {
        _screen.value = Screen.EditTask(TaskDraft.from(t.rec, t.calendar, zone), t.calendar, _state.value.isReadOnly(t.calendar))
    }

    fun saveEvent(draft: EventDraft, source: String?) = op {
        val rec = draft.toRec(zone)
        if (source != null && source != draft.calendar) {
            // Moved to another calendar: written there as a new file, then the old one goes to the trash.
            cal(draft.calendar).saveEvent(rec.copy(file = null))
            draft.original?.file?.let { cal(source).trash(it) }
        } else {
            cal(draft.calendar).saveEvent(rec)
        }
        _screen.value = Screen.Main
        loadAll()
        recompute()
    }

    fun saveTask(draft: TaskDraft, source: String?) = op {
        val rec = draft.toRec(zone)
        if (source != null && source != draft.calendar) {
            cal(draft.calendar).saveTask(rec.copy(file = null))
            draft.original?.file?.let { cal(source).trash(it) }
        } else {
            cal(draft.calendar).saveTask(rec)
        }
        _screen.value = Screen.Main
        loadAll()
        recompute()
    }

    fun setTaskDone(t: TaskItem, done: Boolean) = op {
        val completed = if (done) wireInstant(Instant.now()) else null
        cal(t.calendar).saveTask(t.rec.copy(done = done, completedAt = completed))
        loadAll()
        recompute()
        if (done) _messages.trySend(Msg(R.string.msg_task_done, listOf(t.rec.title.ifBlank { "—" }), reopen = t))
    }

    /** Put a task back as it was before it was completed (the Undo of the completion message). */
    fun reopenTask(t: TaskItem) = op {
        cal(t.calendar).saveTask(t.rec)
        loadAll()
        recompute()
    }

    /** Move an event's or task's file to the trash; the message carries the Undo. */
    fun delete(calendar: String, file: String?, title: String) = op {
        if (file == null) return@op
        val trashed = cal(calendar).trash(file)
        _screen.value = Screen.Main
        _messages.trySend(Msg(R.string.msg_deleted, listOf(title.ifBlank { "—" }), Undo(calendar, trashed)))
        loadAll()
        recompute()
    }

    fun undo(u: Undo) = op {
        cal(u.calendar).restore(u.trashed)
        loadAll()
        recompute()
    }

    // ── Trash and conflicts ──────────────────────────────────────────────────────────────────────

    private fun loadTrash(calendar: String) = op {
        _trash.value = TrashState(loading = true)
        _trash.value = TrashState(cal(calendar).listTrash(), loading = false)
    }

    fun restore(calendar: String, trashed: String) = op {
        cal(calendar).restore(trashed)
        _trash.value = TrashState(cal(calendar).listTrash(), loading = false)
        loadAll()
        recompute()
    }

    fun emptyTrash(calendar: String) = op {
        cal(calendar).emptyTrash()
        _trash.value = TrashState(emptyList(), loading = false)
    }

    private fun loadConflicts(calendar: String) = op {
        _conflicts.value = ConflictsState(cal(calendar).conflicts())
    }

    fun resolve(calendar: String, uid: String, keep: String) = op {
        cal(calendar).resolveConflict(uid, keep)
        _conflicts.value = ConflictsState(cal(calendar).conflicts())
        loadAll()
        recompute()
    }

    // ── Share and import ─────────────────────────────────────────────────────────────────────────

    /** The `.ics` of one file, for the share sheet. Blocking: call off the main thread. */
    suspend fun exportFile(calendar: String, file: String): String = mutex.withLock {
        kotlinx.coroutines.withContext(Dispatchers.IO) { cal(calendar).exportIcs(listOf(file)) }
    }

    /** Another app handed over an `.ics`: ask which calendar takes it. */
    fun offerImport(text: String) {
        if (_state.value.calendars.none { it.writable }) return noTarget()
        _screen.value = Screen.ImportInto(text)
    }

    fun importInto(calendar: String, text: String) = op {
        val report = cal(calendar).importIcs(text, null)
        _screen.value = Screen.Main
        _messages.trySend(Msg(R.string.msg_imported, listOf(report.created.size, report.skipped.size)))
        loadAll()
        recompute()
    }

    // ── Plumbing ─────────────────────────────────────────────────────────────────────────────────

    private fun cal(key: String): AgendaCalendar = sessions[key] ?: throw IllegalStateException(context.getString(R.string.msg_calendar_unavailable))

    /** Run [block] off the main thread, after the previous operation; a failure is logged and shown. */
    private fun op(block: () -> Unit) {
        viewModelScope.launch(Dispatchers.IO) {
            mutex.withLock {
                try {
                    block()
                } catch (e: CancellationException) {
                    throw e
                } catch (e: Exception) {
                    Log.e(TAG, "operation failed", e)
                    report(e)
                    _state.value = _state.value.copy(loading = false, loadedOnce = true)
                }
            }
        }
    }

    private fun report(e: Exception) {
        _messages.trySend(Msg(R.string.msg_error, listOf(describe(e))))
    }

    private fun report(res: Int) {
        _messages.trySend(Msg(res))
    }
}

/** A short, user-readable line for an error from the bridge, the folder or the platform. */
fun describe(e: Exception): String = when (e) {
    is com.localagenda.app.ffi.AgendaException.NotFound -> e.reason
    is com.localagenda.app.ffi.AgendaException.Invalid -> e.reason
    is com.localagenda.app.ffi.AgendaException.Refused -> e.reason
    is com.localagenda.app.ffi.AgendaException.Io -> e.reason
    is com.localagenda.app.ffi.DirException.NotFound -> e.reason
    is com.localagenda.app.ffi.DirException.InvalidInput -> e.reason
    is com.localagenda.app.ffi.DirException.Other -> e.reason
    else -> e.message ?: e.javaClass.simpleName
}
