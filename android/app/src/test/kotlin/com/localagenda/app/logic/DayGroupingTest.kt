package com.localagenda.app.logic

import com.localagenda.app.ffi.OccurrenceRec
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneId
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class DayGroupingTest {
    private val zone = ZoneId.of("America/Sao_Paulo")

    private fun ms(date: String, time: String) = LocalDateTime.parse("${date}T$time").atZone(zone).toInstant().toEpochMilli()

    private fun timed(title: String, d1: String, t1: String, d2: String, t2: String) = Occ(
        "cal",
        OccurrenceRec(
            uid = title, file = "$title.ics", title = title, allDay = false, start = "", end = "",
            startMs = ms(d1, t1), endMs = ms(d2, t2), recurring = false, location = null, origin = null,
        ),
    )

    private fun allDay(title: String, start: String, endExclusive: String) = Occ(
        "cal",
        OccurrenceRec(
            uid = title, file = "$title.ics", title = title, allDay = true, start = start, end = endExclusive,
            startMs = ms(start, "00:00:00"), endMs = ms(endExclusive, "00:00:00"), recurring = false, location = null, origin = null,
        ),
    )

    private val week = DateRange(LocalDate.of(2026, 11, 30), LocalDate.of(2026, 12, 7))

    @Test
    fun groupsByDayAllDayFirstThenByStart() {
        val late = timed("late", "2026-12-01", "15:00:00", "2026-12-01", "16:00:00")
        val early = timed("early", "2026-12-01", "08:00:00", "2026-12-01", "09:00:00")
        val holiday = allDay("holiday", "2026-12-01", "2026-12-02")
        val grouped = groupByDay(listOf(late, early, holiday), week, zone)
        assertEquals(listOf(LocalDate.of(2026, 12, 1)), grouped.keys.toList())
        assertEquals(listOf("holiday", "early", "late"), grouped.getValue(LocalDate.of(2026, 12, 1)).map { it.rec.title })
    }

    @Test
    fun multiDayEventsAppearOnEveryDayTheyTouch() {
        val trip = allDay("trip", "2026-12-02", "2026-12-05")
        val grouped = groupByDay(listOf(trip), week, zone)
        assertEquals(listOf(2, 3, 4), grouped.keys.map { it.dayOfMonth })
    }

    @Test
    fun anEventEndingAtMidnightDoesNotSpillIntoTheNextDay() {
        val e = timed("late", "2026-12-01", "22:00:00", "2026-12-02", "00:00:00")
        assertEquals(listOf(1), groupByDay(listOf(e), week, zone).keys.map { it.dayOfMonth })
    }

    @Test
    fun daysOutsideTheRangeAreDropped() {
        val e = timed("far", "2026-12-20", "10:00:00", "2026-12-20", "11:00:00")
        assertTrue(groupByDay(listOf(e), week, zone).isEmpty())
    }

    @Test
    fun segmentIsClippedToTheDay() {
        val night = timed("night", "2026-12-01", "22:00:00", "2026-12-02", "02:00:00")
        assertEquals(Seg(22 * 60, 24 * 60), segmentOn(night, LocalDate.of(2026, 12, 1), zone))
        assertEquals(Seg(0, 2 * 60), segmentOn(night, LocalDate.of(2026, 12, 2), zone))
    }

    @Test
    fun segmentHasAMinimumHeight() {
        val point = timed("p", "2026-12-01", "10:00:00", "2026-12-01", "10:00:00")
        assertEquals(Seg(600, 630), segmentOn(point, LocalDate.of(2026, 12, 1), zone))
    }

    @Test
    fun overlappingSegmentsShareColumns() {
        val placed = layoutColumns(listOf(Seg(540, 600), Seg(570, 630), Seg(700, 720)))
        assertEquals(listOf(Placed(0, 0, 2), Placed(1, 1, 2), Placed(2, 0, 1)), placed)
    }

    @Test
    fun aFreedColumnIsReused() {
        // 0 and 1 overlap; 2 starts after 0 ended but still overlaps 1: it takes column 0 again.
        val placed = layoutColumns(listOf(Seg(540, 600), Seg(560, 700), Seg(610, 650)))
        assertEquals(listOf(Placed(0, 0, 2), Placed(1, 1, 2), Placed(2, 0, 2)), placed)
    }
}
