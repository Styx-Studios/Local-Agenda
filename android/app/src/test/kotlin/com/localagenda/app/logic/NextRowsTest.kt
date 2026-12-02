package com.localagenda.app.logic

import com.localagenda.app.ffi.OccurrenceRec
import java.time.LocalDateTime
import java.time.ZoneId
import org.junit.Assert.assertEquals
import org.junit.Test

class NextRowsTest {
    private val zone = ZoneId.of("America/Cuiaba")
    private fun ms(s: String) = LocalDateTime.parse(s).atZone(zone).toInstant().toEpochMilli()
    private val now = ms("2026-12-02T10:00:00")

    private fun ev(title: String, start: String, end: String) = Occ(
        "cal",
        OccurrenceRec(uid = title, file = "$title.ics", title = title, allDay = false, start = "", end = "", startMs = ms(start), endMs = ms(end), recurring = false, location = null, origin = null),
    )

    private fun allDay(title: String, day: String, next: String) = Occ(
        "cal",
        OccurrenceRec(uid = title, file = "$title.ics", title = title, allDay = true, start = day, end = next, startMs = ms(day + "T00:00:00"), endMs = ms(next + "T00:00:00"), recurring = false, location = null, origin = null),
    )

    private fun rows(vararg o: Occ, max: Int = NEXT_ROWS_MAX) = nextRows(o.toList(), { "#336699" }, now, zone, max)

    @Test fun todayAndTomorrowOnly() {
        val r = rows(ev("a", "2026-12-02T11:00:00", "2026-12-02T12:00:00"), ev("b", "2026-12-03T09:00:00", "2026-12-03T10:00:00"), ev("c", "2026-12-04T09:00:00", "2026-12-04T10:00:00"))
        assertEquals(listOf("a", "b"), r.map { it.uid })
        assertEquals(listOf(false, true), r.map { it.tomorrow })
    }

    @Test fun whatAlreadyEndedTodayIsLeftOut() {
        val r = rows(ev("old", "2026-12-02T08:00:00", "2026-12-02T09:00:00"), ev("now", "2026-12-02T09:30:00", "2026-12-02T10:30:00"))
        assertEquals(listOf("now"), r.map { it.uid })
    }

    @Test fun allDayComesFirstInItsDay() {
        val r = rows(ev("timed", "2026-12-02T11:00:00", "2026-12-02T12:00:00"), allDay("day", "2026-12-02", "2026-12-03"))
        assertEquals(listOf("day", "timed"), r.map { it.uid })
    }

    @Test fun capped() = assertEquals(2, rows(ev("a", "2026-12-02T11:00:00", "2026-12-02T12:00:00"), ev("b", "2026-12-02T13:00:00", "2026-12-02T14:00:00"), ev("c", "2026-12-02T15:00:00", "2026-12-02T16:00:00"), max = 2).size)

    @Test fun storageRoundTrip() {
        val r = rows(ev("a", "2026-12-02T11:00:00", "2026-12-02T12:00:00"))
        assertEquals(r, decodeRows(encodeRows(r)))
        assertEquals(emptyList<NextRow>(), decodeRows("garbage"))
    }
}
