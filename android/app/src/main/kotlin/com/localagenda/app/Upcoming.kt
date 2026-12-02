package com.localagenda.app

import com.localagenda.app.ffi.AgendaCalendar
import com.localagenda.app.ffi.OccurrenceRec
import com.localagenda.app.ffi.isKnownZone
import java.time.Duration
import java.time.ZoneId
import java.time.ZonedDateTime
import java.time.temporal.ChronoUnit

/** What the first screen shows: the calendar's name, what is coming and what needs attention. */
data class Upcoming(
    val calendarName: String,
    val occurrences: List<OccurrenceRec>,
    val unreadableFiles: Int,
    val conflicts: Int,
)

/** The zone the core lays times out for: the device zone when the core knows it, else UTC. */
fun deviceZone(): String = ZoneId.systemDefault().id.takeIf { isKnownZone(it) } ?: "UTC"

/** Read the calendar and expand its events from the start of today for [days] days. Blocking: call off the main thread. */
fun readUpcoming(calendar: AgendaCalendar, days: Long = 30, now: ZonedDateTime = ZonedDateTime.now()): Upcoming {
    val loaded = calendar.load()
    val zone = deviceZone()
    val from = now.withZoneSameInstant(ZoneId.of(zone)).truncatedTo(ChronoUnit.DAYS).toInstant()
    val to = from.plus(Duration.ofDays(days))
    val found = calendar.eventsBetween(from.toString(), to.toString(), zone)
    return Upcoming(calendar.info().name, found.occurrences, loaded.warnings.size, loaded.conflicts.size)
}
