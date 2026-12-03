package com.localagenda.app.mirror

import android.content.Context
import android.util.Log
import com.localagenda.app.data.CalendarRef
import com.localagenda.app.data.CalendarStore
import com.localagenda.app.ffi.AgendaCalendar
import com.localagenda.app.ffi.ItemRec
import com.localagenda.app.logic.MirrorCalendar
import com.localagenda.app.logic.MirrorEvent
import com.localagenda.app.logic.colorArgb
import com.localagenda.app.logic.fallbackColor
import com.localagenda.app.logic.mirrorEvent
import com.localagenda.app.logic.mirrorWindow
import java.time.Instant
import kotlinx.coroutines.CancellationException

private const val TAG = "SystemMirror"

/** A calendar that was just read: the open calendar and what its folder holds. */
class OpenedCalendar(val cal: AgendaCalendar, val items: List<ItemRec>)

fun mirrorCalendarOf(ref: CalendarRef): MirrorCalendar =
    MirrorCalendar(ref.key, ref.name, colorArgb(ref.color) ?: colorArgb(fallbackColor(ref.key)) ?: 0)

/**
 * The occurrences of one calendar inside the mirror window, as system-calendar events. The notes
 * come from the event of the same uid (occurrences do not carry them).
 */
fun mirrorEventsOf(opened: OpenedCalendar, zone: String, nowMs: Long): List<MirrorEvent> {
    val window = mirrorWindow(nowMs)
    val notes = HashMap<String, String?>()
    for (item in opened.items) {
        val event = (item as? ItemRec.Event)?.event ?: continue
        notes.putIfAbsent(event.uid, event.notes)
    }
    val found = opened.cal.eventsBetween(Instant.ofEpochMilli(window.fromMs).toString(), Instant.ofEpochMilli(window.toMs).toString(), zone)
    return found.occurrences.mapNotNull { o ->
        mirrorEvent(o.uid, o.title, o.allDay, o.start, o.end, o.startMs, o.endMs, o.location, notes[o.uid], zone)
    }
}

/**
 * After the folders were read: bring the system-calendar copy up to date when the user turned it
 * on. [refs] are all the calendars in the app (with the names and colors just read), [opened] the
 * ones that could be read now; one that could not keeps its last copy. Never throws: the copy is
 * an extra, it must not break a reload.
 */
fun mirrorAfterRead(context: Context, store: CalendarStore, refs: List<CalendarRef>, opened: Map<String, OpenedCalendar>, zone: String, nowMs: Long) {
    if (!store.mirrorOn || !SystemMirror.hasPermission(context)) return
    try {
        val skipped = store.mirrorSkipped
        val sources = refs.filter { it.key !in skipped }.map { ref ->
            val events = opened[ref.key]?.let { o ->
                try {
                    mirrorEventsOf(o, zone, nowMs)
                } catch (e: Exception) {
                    if (e is CancellationException) throw e
                    Log.e(TAG, "cannot lay out ${ref.name} for the system calendar", e)
                    null
                }
            }
            MirrorSource(mirrorCalendarOf(ref), events)
        }
        SystemMirror.sync(context, sources, zone)
    } catch (e: Exception) {
        if (e is CancellationException) throw e
        Log.e(TAG, "cannot update the system calendar", e)
    }
}
