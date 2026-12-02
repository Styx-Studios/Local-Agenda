package com.localagenda.app.logic

import java.time.DayOfWeek
import java.time.LocalDate
import java.time.temporal.TemporalAdjusters

/** The calendar views. Tasks are a separate tab, not a mode of the calendar. */
enum class ViewMode { AGENDA, DAY, THREE_DAY, WEEK, MONTH }

/** Whole days, [start] inclusive to [endExclusive]. */
data class DateRange(val start: LocalDate, val endExclusive: LocalDate) {
    val days: List<LocalDate>
        get() = generateSequence(start) { it.plusDays(1) }.takeWhile { it < endExclusive }.toList()

    operator fun contains(day: LocalDate): Boolean = day >= start && day < endExclusive
}

const val AGENDA_DAYS = 30L

fun startOfWeek(day: LocalDate, weekStart: DayOfWeek): LocalDate = day.with(TemporalAdjusters.previousOrSame(weekStart))

/** The days a view shows around [anchor]. The month is a grid of whole weeks (4 to 6 rows). */
fun rangeFor(mode: ViewMode, anchor: LocalDate, weekStart: DayOfWeek): DateRange = when (mode) {
    ViewMode.AGENDA -> DateRange(anchor, anchor.plusDays(AGENDA_DAYS))
    ViewMode.DAY -> DateRange(anchor, anchor.plusDays(1))
    ViewMode.THREE_DAY -> DateRange(anchor, anchor.plusDays(3))
    ViewMode.WEEK -> startOfWeek(anchor, weekStart).let { DateRange(it, it.plusDays(7)) }
    ViewMode.MONTH -> {
        val first = startOfWeek(anchor.withDayOfMonth(1), weekStart)
        val last = startOfWeek(anchor.withDayOfMonth(anchor.lengthOfMonth()), weekStart)
        DateRange(first, last.plusDays(7))
    }
}

/** Move the anchor [steps] units of the view (previous: negative). */
fun shift(mode: ViewMode, anchor: LocalDate, steps: Int): LocalDate = when (mode) {
    ViewMode.AGENDA, ViewMode.WEEK -> anchor.plusWeeks(steps.toLong())
    ViewMode.DAY -> anchor.plusDays(steps.toLong())
    ViewMode.THREE_DAY -> anchor.plusDays(3L * steps)
    ViewMode.MONTH -> anchor.plusMonths(steps.toLong())
}
