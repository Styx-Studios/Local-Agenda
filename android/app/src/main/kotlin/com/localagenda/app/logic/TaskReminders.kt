package com.localagenda.app.logic

import com.localagenda.app.ffi.TaskRec
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.ZoneId
import java.time.ZoneOffset

/** A task with only a due date is due at this hour of the device's day. */
const val DATE_ONLY_DUE_HOUR = 9

/** The instant a task falls due (epoch ms): its time when it has one, 9:00 on the day when it has only a date. Null if unreadable. */
fun taskDueInstant(due: String, device: ZoneId): Long? {
    val w = parseWire(due) ?: return null
    val time = w.time ?: LocalTime.of(DATE_ONLY_DUE_HOUR, 0)
    val local = LocalDateTime.of(w.date, time)
    return when (val tz = w.tz) {
        Tz.Utc -> local.toInstant(ZoneOffset.UTC).toEpochMilli()
        is Tz.Zoned -> local.atZone(runCatching { ZoneId.of(tz.id) }.getOrDefault(device)).toInstant().toEpochMilli()
        Tz.Floating -> local.atZone(device).toInstant().toEpochMilli()
    }
}

/**
 * The reminder sources of the open tasks that have a due date: at the due instant, or at each of the task's own
 * reminders (minutes before it). Done tasks give none. They go through the same planner as the events' reminders.
 */
fun taskSources(tasks: List<TaskRec>, calendar: String, calendarName: String, ring: Boolean, device: ZoneId): List<ReminderSource> =
    tasks.mapNotNull { t ->
        if (t.done) return@mapNotNull null
        val at = t.due?.let { taskDueInstant(it, device) } ?: return@mapNotNull null
        ReminderSource(calendar, calendarName, ring, t.uid, t.title, at, false, t.reminders.ifEmpty { listOf(0) })
    }
