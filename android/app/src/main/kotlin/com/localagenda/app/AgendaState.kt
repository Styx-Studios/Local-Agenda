package com.localagenda.app

import androidx.annotation.StringRes
import com.localagenda.app.data.CalendarRef
import com.localagenda.app.data.CalendarStore
import com.localagenda.app.ffi.ConflictRec
import com.localagenda.app.ffi.TaskRec
import com.localagenda.app.ffi.TrashedRec
import com.localagenda.app.logic.EventDraft
import com.localagenda.app.logic.fallbackColor
import com.localagenda.app.logic.Occ
import com.localagenda.app.logic.TaskDraft
import com.localagenda.app.logic.ViewMode
import java.time.LocalDate

/** A calendar as the side panel shows it. [error] is set when the folder cannot be read now. */
data class CalendarEntry(
    val ref: CalendarRef,
    val name: String,
    val color: String?,
    val error: String?,
    /** The grant is gone (not just a read error): the panel offers "pick again". */
    val needsPick: Boolean,
    val warnings: Int,
    val conflicts: Int,
    /** Events and tasks in the calendar, for the side panel. */
    val count: Int = 0,
) {
    val key: String get() = ref.key

    /** The calendar's color, or a stable one from the palette when it has none (so two calendars never look alike). */
    val shownColor: String get() = color ?: fallbackColor(ref.key)
    val available: Boolean get() = error == null
}

enum class Tab { CALENDAR, TASKS }

/** The copy in the system calendar: whether the user turned it on, and the calendars left out of it. */
data class MirrorUi(val on: Boolean, val skipped: Set<String>)

data class TaskItem(val calendar: String, val rec: TaskRec)

data class MainState(
    val calendars: List<CalendarEntry> = emptyList(),
    /** A calendar key or [CalendarStore.ALL]. */
    val selected: String = CalendarStore.ALL,
    val mode: ViewMode = ViewMode.AGENDA,
    val tab: Tab = Tab.CALENDAR,
    val anchor: LocalDate = LocalDate.now(),
    val occurrences: List<Occ> = emptyList(),
    val tasks: List<TaskItem> = emptyList(),
    /** An expansion that was cut short or a rule that could not be read, for a one-line note. */
    val note: String? = null,
    val loading: Boolean = true,
    /** The first read has finished (so "no calendars" is real, not "not loaded yet"). */
    val loadedOnce: Boolean = false,
    val theme: String = "system",
) {
    fun colorOf(calendar: String): String? = calendars.firstOrNull { it.key == calendar }?.shownColor
    fun nameOf(calendar: String): String = calendars.firstOrNull { it.key == calendar }?.name.orEmpty()
}

/** One screen of the app besides the main one. */
sealed interface Screen {
    data object Main : Screen
    data class EditEvent(val draft: EventDraft, val sourceCalendar: String?, val recurringNote: Boolean) : Screen
    data class EditTask(val draft: TaskDraft, val sourceCalendar: String?) : Screen
    data class Trash(val calendar: String) : Screen
    data class Conflicts(val calendar: String) : Screen
    data object Settings : Screen
    data object Health : Screen
    /** An `.ics` came from another app: choose the calendar it goes into. */
    data class ImportInto(val text: String) : Screen
}

data class TrashState(val items: List<TrashedRec> = emptyList(), val loading: Boolean = true)

data class ConflictsState(val conflicts: List<ConflictRec> = emptyList())

/** Something the UI says once (a snackbar). [undo] makes it carry an Undo action. */
data class Msg(@StringRes val res: Int, val args: List<Any> = emptyList(), val undo: Undo? = null, val reopen: TaskItem? = null)

/** Bring [trashed] back into [calendar]. */
data class Undo(val calendar: String, val trashed: String)
