package com.localagenda.app.logic

import com.localagenda.app.ffi.EventRec
import com.localagenda.app.ffi.TaskRec
import java.time.Duration
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.ZoneId
import java.time.temporal.ChronoUnit

enum class DraftProblem { TITLE_EMPTY, END_BEFORE_START }

/**
 * An event as the editor shows it. Dates are inclusive here (the last day of an all-day event);
 * [toRec] turns them into the wire form. What the form does not show (UID, EXDATEs, origin,
 * sequence) comes from [original] and is written back as it was.
 */
data class EventDraft(
    val original: EventRec?,
    val calendar: String,
    val title: String,
    val allDay: Boolean,
    val startDate: LocalDate,
    val startTime: LocalTime,
    val endDate: LocalDate,
    val endTime: LocalTime,
    /** Zone to write the times in; `null` keeps them floating. */
    val tzid: String?,
    val location: String?,
    val notes: String?,
    val reminders: List<Int>,
    val rule: ParsedRule,
) {
    fun problem(): DraftProblem? {
        if (endDate < startDate) return DraftProblem.END_BEFORE_START
        if (!allDay && endDate == startDate && endTime < startTime) return DraftProblem.END_BEFORE_START
        return null
    }

    /** Move the start and keep the length: the end follows (all-day: the same number of days). */
    fun withStart(date: LocalDate, time: LocalTime): EventDraft {
        if (allDay) {
            val span = ChronoUnit.DAYS.between(startDate, endDate).coerceAtLeast(0)
            return copy(startDate = date, endDate = date.plusDays(span))
        }
        val length = Duration.between(LocalDateTime.of(startDate, startTime), LocalDateTime.of(endDate, endTime)).let { if (it.isNegative) Duration.ZERO else it }
        val end = LocalDateTime.of(date, time).plus(length)
        return copy(startDate = date, startTime = time, endDate = end.toLocalDate(), endTime = end.toLocalTime())
    }

    fun toRec(device: ZoneId): EventRec {
        val (start, end) = if (allDay) {
            wireDate(startDate) to wireDate(endDate.plusDays(1))
        } else {
            wireDateTime(startDate, startTime, tzid) to wireDateTime(endDate, endTime, tzid)
        }
        val recurrence = when (val r = rule) {
            is ParsedRule.Custom -> r.raw.ifBlank { null }
            is ParsedRule.Simple -> buildRule(r.form, allDay, tzid?.let { runCatching { ZoneId.of(it) }.getOrNull() } ?: device)
        }
        return EventRec(
            uid = original?.uid.orEmpty(),
            file = original?.file,
            title = title.trim(),
            start = start,
            end = end,
            location = location?.trim()?.ifEmpty { null },
            notes = notes?.trim()?.ifEmpty { null },
            recurrence = recurrence,
            exdates = original?.exdates.orEmpty(),
            reminders = reminders,
            cancelled = original?.cancelled ?: false,
            origin = original?.origin,
            sequence = original?.sequence ?: 0u,
            lastModified = original?.lastModified,
        )
    }

    companion object {
        /** A new event on [day]: the next full hour from [now] (rolling to the next day), one hour long. */
        fun new(day: LocalDate, now: LocalDateTime, calendar: String, device: ZoneId): EventDraft {
            var start = LocalDateTime.of(day, LocalTime.of(now.hour, 0)).plusHours(1)
            if (day != now.toLocalDate()) start = LocalDateTime.of(day, LocalTime.of(9, 0))
            val end = start.plusHours(1)
            return EventDraft(
                original = null, calendar = calendar, title = "", allDay = false,
                startDate = start.toLocalDate(), startTime = start.toLocalTime(),
                endDate = end.toLocalDate(), endTime = end.toLocalTime(),
                tzid = device.id, location = null, notes = null, reminders = emptyList(),
                rule = ParsedRule.Simple(RecurrenceForm()),
            )
        }

        /** A new one-hour event starting at [time] on [day], snapped to the nearest quarter hour (for a long press on the grid). */
        fun at(day: LocalDate, time: LocalTime, calendar: String, device: ZoneId): EventDraft {
            val start = LocalDateTime.of(day, snapToQuarter(time))
            val end = start.plusHours(1)
            return new(day, start, calendar, device).copy(
                startDate = start.toLocalDate(), startTime = start.toLocalTime(), endDate = end.toLocalDate(), endTime = end.toLocalTime(),
            )
        }

        fun from(rec: EventRec, calendar: String, device: ZoneId): EventDraft {
            val start = parseWire(rec.start)
            val startLocal = start?.let { localView(it, device) }
            val allDay = start != null && start.time == null
            val fallbackDay = start?.date ?: LocalDate.now(device)
            val end = rec.end?.let(::parseWire)
            val endLocal = end?.let { localView(it, device) }
            val startAt = startLocal?.first ?: LocalDateTime.of(fallbackDay, LocalTime.MIDNIGHT)
            val tz = startLocal?.second
            val endAt = when {
                allDay -> end?.date?.minusDays(1)?.let { LocalDateTime.of(maxOf(it, startAt.toLocalDate()), LocalTime.MIDNIGHT) } ?: startAt
                else -> endLocal?.first ?: startAt
            }
            return EventDraft(
                original = rec, calendar = calendar, title = rec.title, allDay = allDay,
                startDate = startAt.toLocalDate(), startTime = startAt.toLocalTime(),
                endDate = endAt.toLocalDate(), endTime = endAt.toLocalTime(),
                tzid = tz ?: if (start?.tz == Tz.Floating && !allDay) null else device.id,
                location = rec.location, notes = rec.notes, reminders = rec.reminders.sorted(),
                rule = parseRule(rec.recurrence, device),
            )
        }
    }
}

/** A task as the editor shows it: an optional due date, with or without a time of day. */
data class TaskDraft(
    val original: TaskRec?,
    val calendar: String,
    val title: String,
    val due: LocalDate?,
    val dueTime: LocalTime?,
    val tzid: String?,
    val notes: String?,
    val done: Boolean,
) {
    fun problem(): DraftProblem? = null

    fun toRec(device: ZoneId): TaskRec {
        val dueWire = due?.let { d -> dueTime?.let { wireDateTime(d, it, tzid ?: device.id) } ?: wireDate(d) }
        val base = original
        return TaskRec(
            uid = base?.uid.orEmpty(),
            file = base?.file,
            title = title.trim(),
            notes = notes?.trim()?.ifEmpty { null },
            start = base?.start,
            due = dueWire,
            done = done,
            completedAt = if (done) base?.completedAt else null,
            priority = base?.priority,
            recurrence = base?.recurrence,
            reminders = base?.reminders.orEmpty(),
            origin = base?.origin,
            sequence = base?.sequence ?: 0u,
            lastModified = base?.lastModified,
        )
    }

    companion object {
        fun new(calendar: String) = TaskDraft(null, calendar, "", null, null, null, null, false)

        fun from(rec: TaskRec, calendar: String, device: ZoneId): TaskDraft {
            val due = rec.due?.let(::parseWire)
            val local = due?.let { localView(it, device) }
            return TaskDraft(
                original = rec, calendar = calendar, title = rec.title,
                due = due?.date?.let { local?.first?.toLocalDate() ?: it },
                dueTime = if (due?.time != null) local?.first?.toLocalTime() else null,
                tzid = local?.second, notes = rec.notes, done = rec.done,
            )
        }
    }
}

/** [time] moved to the nearest quarter hour; 23:53 and later stay at 23:45 so the day does not roll over. */
fun snapToQuarter(time: LocalTime): LocalTime {
    val minutes = ((time.hour * 60 + time.minute + 7) / 15 * 15).coerceAtMost(23 * 60 + 45)
    return LocalTime.of(minutes / 60, minutes % 60)
}
