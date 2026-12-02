package com.localagenda.app.logic

import java.time.DayOfWeek
import java.time.LocalDate
import org.junit.Assert.assertEquals
import org.junit.Test

class ViewRangeTest {
    private val sunday = DayOfWeek.SUNDAY
    private val monday = DayOfWeek.MONDAY
    private val wed = LocalDate.of(2026, 12, 2) // a Wednesday

    @Test
    fun dayAndThreeDay() {
        assertEquals(DateRange(wed, wed.plusDays(1)), rangeFor(ViewMode.DAY, wed, monday))
        assertEquals(DateRange(wed, wed.plusDays(3)), rangeFor(ViewMode.THREE_DAY, wed, monday))
    }

    @Test
    fun weekStartsOnTheLocaleDay() {
        assertEquals(DateRange(LocalDate.of(2026, 11, 30), LocalDate.of(2026, 12, 7)), rangeFor(ViewMode.WEEK, wed, monday))
        assertEquals(DateRange(LocalDate.of(2026, 11, 29), LocalDate.of(2026, 12, 6)), rangeFor(ViewMode.WEEK, wed, sunday))
    }

    @Test
    fun agendaIsThirtyDaysFromTheAnchor() {
        assertEquals(DateRange(wed, wed.plusDays(30)), rangeFor(ViewMode.AGENDA, wed, monday))
    }

    @Test
    fun monthGridCoversWholeWeeks() {
        // December 2026: starts on a Tuesday, ends on a Thursday.
        val r = rangeFor(ViewMode.MONTH, wed, monday)
        assertEquals(LocalDate.of(2026, 11, 30), r.start)
        assertEquals(LocalDate.of(2027, 1, 4), r.endExclusive)
        assertEquals(35, r.days.size)
        // February 2027 starts on a Monday and has 28 days: exactly four weeks.
        val feb = rangeFor(ViewMode.MONTH, LocalDate.of(2027, 2, 10), monday)
        assertEquals(28, feb.days.size)
        // A month that needs six rows.
        val aug = rangeFor(ViewMode.MONTH, LocalDate.of(2026, 8, 15), monday)
        assertEquals(42, aug.days.size)
    }

    @Test
    fun shiftMovesByTheViewUnit() {
        assertEquals(wed.plusDays(1), shift(ViewMode.DAY, wed, 1))
        assertEquals(wed.minusDays(3), shift(ViewMode.THREE_DAY, wed, -1))
        assertEquals(wed.plusDays(7), shift(ViewMode.WEEK, wed, 1))
        assertEquals(wed.plusDays(7), shift(ViewMode.AGENDA, wed, 1))
        assertEquals(LocalDate.of(2027, 1, 2), shift(ViewMode.MONTH, wed, 1))
        // Month end clamps instead of overflowing.
        assertEquals(LocalDate.of(2026, 2, 28), shift(ViewMode.MONTH, LocalDate.of(2026, 1, 31), 1))
    }
}
