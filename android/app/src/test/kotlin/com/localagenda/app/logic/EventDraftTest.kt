package com.localagenda.app.logic

import com.localagenda.app.ffi.EventRec
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.ZoneId
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class EventDraftTest {
    private val zone = ZoneId.of("America/Sao_Paulo")

    private fun rec(start: String, end: String?, recurrence: String? = null) = EventRec(
        uid = "u1", file = "u1.ics", title = "T", start = start, end = end, location = "L", notes = "N",
        recurrence = recurrence, exdates = listOf("2026-12-08"), reminders = listOf(10), cancelled = false,
        origin = "hameko", sequence = 3u, lastModified = null,
    )

    @Test
    fun wireParsing() {
        assertEquals(WireWhen(LocalDate.of(2026, 12, 1), null, Tz.Floating), parseWire("2026-12-01"))
        assertEquals(WireWhen(LocalDate.of(2026, 12, 1), LocalTime.of(9, 0), Tz.Floating), parseWire("2026-12-01T09:00:00"))
        assertEquals(WireWhen(LocalDate.of(2026, 12, 1), LocalTime.of(9, 0), Tz.Zoned("America/Sao_Paulo")), parseWire("2026-12-01T09:00:00[America/Sao_Paulo]"))
        assertEquals(WireWhen(LocalDate.of(2026, 12, 1), LocalTime.of(9, 0), Tz.Utc), parseWire("2026-12-01T09:00:00Z"))
        assertNull(parseWire("nonsense"))
    }

    @Test
    fun newEventStartsOnTheNextHourForAnHour() {
        val d = EventDraft.new(LocalDate.of(2026, 12, 1), LocalDateTime.of(2026, 12, 1, 14, 20), "cal", zone)
        assertEquals(LocalTime.of(15, 0), d.startTime)
        assertEquals(LocalTime.of(16, 0), d.endTime)
        val rec = d.toRec(zone)
        assertEquals("2026-12-01T15:00:00[America/Sao_Paulo]", rec.start)
        assertEquals("2026-12-01T16:00:00[America/Sao_Paulo]", rec.end)
        assertEquals("", rec.uid)
        assertNull(rec.file)
    }

    @Test
    fun lateEveningStartRollsToTheNextDay() {
        val d = EventDraft.new(LocalDate.of(2026, 12, 1), LocalDateTime.of(2026, 12, 1, 23, 30), "cal", zone)
        assertEquals(LocalDate.of(2026, 12, 2), d.startDate)
        assertEquals(LocalTime.of(0, 0), d.startTime)
    }

    @Test
    fun allDayEndIsExclusiveOnTheWireInclusiveInTheForm() {
        val d = EventDraft.from(rec("2026-12-01", "2026-12-04"), "cal", zone)
        assertTrue(d.allDay)
        assertEquals(LocalDate.of(2026, 12, 3), d.endDate)
        val out = d.toRec(zone)
        assertEquals("2026-12-01", out.start)
        assertEquals("2026-12-04", out.end)
    }

    @Test
    fun allDayWithoutEndIsOneDay() {
        val d = EventDraft.from(rec("2026-12-01", null), "cal", zone)
        assertEquals(LocalDate.of(2026, 12, 1), d.endDate)
        assertEquals("2026-12-02", d.toRec(zone).end)
    }

    @Test
    fun utcTimesShowInTheDeviceZoneAndAreSavedThere() {
        val d = EventDraft.from(rec("2026-12-01T12:00:00Z", "2026-12-01T13:30:00Z"), "cal", zone)
        assertEquals(LocalTime.of(9, 0), d.startTime)
        assertEquals(LocalTime.of(10, 30), d.endTime)
        assertEquals("2026-12-01T09:00:00[America/Sao_Paulo]", d.toRec(zone).start)
    }

    @Test
    fun anotherZoneAndFloatingAreKept() {
        val z = EventDraft.from(rec("2026-12-01T09:00:00[Europe/Lisbon]", "2026-12-01T10:00:00[Europe/Lisbon]"), "cal", zone)
        assertEquals("2026-12-01T09:00:00[Europe/Lisbon]", z.toRec(zone).start)
        val f = EventDraft.from(rec("2026-12-01T09:00:00", null), "cal", zone)
        assertEquals("2026-12-01T09:00:00", f.toRec(zone).start)
        assertEquals("2026-12-01T09:00:00", f.toRec(zone).end)
    }

    @Test
    fun savingKeepsWhatTheFormDoesNotShow() {
        val out = EventDraft.from(rec("2026-12-01T09:00:00[America/Sao_Paulo]", null), "cal", zone).copy(title = "New").toRec(zone)
        assertEquals("New", out.title)
        assertEquals("u1", out.uid)
        assertEquals("u1.ics", out.file)
        assertEquals(listOf("2026-12-08"), out.exdates)
        assertEquals("hameko", out.origin)
        assertEquals(3u, out.sequence)
        assertEquals(listOf(10), out.reminders)
        assertEquals("L", out.location)
    }

    @Test
    fun blankTextBecomesNull() {
        val out = EventDraft.from(rec("2026-12-01", null), "cal", zone).copy(location = "  ", notes = "").toRec(zone)
        assertNull(out.location)
        assertNull(out.notes)
    }

    @Test
    fun customRuleIsPassedThroughUntouched() {
        val d = EventDraft.from(rec("2026-12-01T09:00:00[America/Sao_Paulo]", null, "FREQ=WEEKLY;BYDAY=MO,WE"), "cal", zone)
        assertEquals(ParsedRule.Custom("FREQ=WEEKLY;BYDAY=MO,WE"), d.rule)
        assertEquals("FREQ=WEEKLY;BYDAY=MO,WE", d.toRec(zone).recurrence)
    }

    @Test
    fun simpleRuleIsWrittenFromTheForm() {
        val d = EventDraft.from(rec("2026-12-01T09:00:00[America/Sao_Paulo]", null, "FREQ=DAILY;COUNT=3"), "cal", zone)
        val changed = d.copy(rule = ParsedRule.Simple(RecurrenceForm(Freq.WEEKLY)))
        assertEquals("FREQ=WEEKLY", changed.toRec(zone).recurrence)
    }

    @Test
    fun validation() {
        val ok = EventDraft.new(LocalDate.of(2026, 12, 1), LocalDateTime.of(2026, 12, 1, 8, 0), "cal", zone)
        assertNull(ok.problem())
        assertEquals(DraftProblem.END_BEFORE_START, ok.copy(endTime = LocalTime.of(8, 0).minusHours(1)).problem())
        assertEquals(DraftProblem.END_BEFORE_START, ok.copy(allDay = true, endDate = ok.startDate.minusDays(1)).problem())
    }

    @Test
    fun movingTheStartKeepsTheLength() {
        val d = EventDraft.new(LocalDate.of(2026, 12, 1), LocalDateTime.of(2026, 12, 1, 8, 0), "cal", zone) // 09:00-10:00
        val moved = d.withStart(LocalDate.of(2026, 12, 3), LocalTime.of(23, 30))
        assertEquals(LocalDate.of(2026, 12, 4), moved.endDate)
        assertEquals(LocalTime.of(0, 30), moved.endTime)
        val trip = EventDraft.from(rec("2026-12-01", "2026-12-04"), "cal", zone) // 3 days
        assertEquals(LocalDate.of(2026, 12, 12), trip.withStart(LocalDate.of(2026, 12, 10), LocalTime.MIDNIGHT).endDate)
    }

    @Test
    fun taskDraftDueDateOrDateTime() {
        val base = TaskDraft.new("cal")
        assertNull(base.toRec(zone).due)
        val withDate = base.copy(title = "x", due = LocalDate.of(2026, 12, 5))
        assertEquals("2026-12-05", withDate.toRec(zone).due)
        val withTime = withDate.copy(dueTime = LocalTime.of(17, 30))
        assertEquals("2026-12-05T17:30:00[America/Sao_Paulo]", withTime.toRec(zone).due)
    }
}
