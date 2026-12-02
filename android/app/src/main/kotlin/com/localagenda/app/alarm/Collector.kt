package com.localagenda.app.alarm

import com.localagenda.app.ffi.AgendaCalendar
import com.localagenda.app.ffi.ItemRec
import com.localagenda.app.logic.HORIZON_MS
import com.localagenda.app.logic.MINUTE_MS
import com.localagenda.app.logic.ReminderSource
import java.time.Instant

/**
 * The reminder sources of one open calendar for the next days. Occurrences do not carry reminders,
 * so they come from the event of the same uid (a recurring event has the same reminders in each
 * occurrence). A cancelled event gives none.
 */
fun collectSources(cal: AgendaCalendar, items: List<ItemRec>, key: String, name: String, ring: Boolean, zone: String, now: Long): List<ReminderSource> {
    val from = Instant.ofEpochMilli(now - MINUTE_MS).toString()
    // A day beyond the horizon: a reminder of a week before reaches events up to 14 days away.
    val to = Instant.ofEpochMilli(now + HORIZON_MS + 14L * 24 * 60 * MINUTE_MS).toString()
    val events = items.mapNotNull { (it as? ItemRec.Event)?.event }.filter { !it.cancelled && it.reminders.isNotEmpty() }.associateBy { it.uid }
    if (events.isEmpty()) return emptyList()
    return cal.eventsBetween(from, to, zone).occurrences.mapNotNull { o ->
        val e = events[o.uid] ?: return@mapNotNull null
        ReminderSource(key, name, ring, o.uid, o.title, o.startMs, o.allDay, e.reminders)
    }
}
