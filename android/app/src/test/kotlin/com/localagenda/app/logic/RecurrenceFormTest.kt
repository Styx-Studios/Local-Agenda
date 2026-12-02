package com.localagenda.app.logic

import java.time.LocalDate
import java.time.ZoneId
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class RecurrenceFormTest {
    private val zone = ZoneId.of("America/Sao_Paulo")

    private fun simple(rule: String?): RecurrenceForm = (parseRule(rule, zone) as ParsedRule.Simple).form

    @Test
    fun noRuleIsNone() {
        assertEquals(RecurrenceForm(), simple(null))
        assertEquals(RecurrenceForm(), simple("  "))
        assertNull(buildRule(RecurrenceForm(), allDay = false, zone))
    }

    @Test
    fun simpleFrequencies() {
        assertEquals(Freq.DAILY, simple("FREQ=DAILY").freq)
        assertEquals(Freq.WEEKLY, simple("RRULE:FREQ=WEEKLY").freq)
        assertEquals(Freq.MONTHLY, simple("freq=monthly").freq)
        assertEquals(Freq.YEARLY, simple("FREQ=YEARLY;INTERVAL=1").freq)
    }

    @Test
    fun countAndUntil() {
        assertEquals(RecurrenceForm(Freq.DAILY, EndKind.COUNT, count = 5), simple("FREQ=DAILY;COUNT=5"))
        assertEquals(RecurrenceForm(Freq.WEEKLY, EndKind.UNTIL, until = LocalDate.of(2026, 12, 31)), simple("FREQ=WEEKLY;UNTIL=20261231"))
        // A UTC UNTIL is read in the device zone: 01:00Z on the 1st is still the 30th in Sao Paulo.
        assertEquals(LocalDate.of(2026, 11, 30), simple("FREQ=DAILY;UNTIL=20261201T010000Z").until)
    }

    @Test
    fun anythingElseIsCustomAndKeptVerbatim() {
        for (raw in listOf("FREQ=WEEKLY;BYDAY=MO,WE", "FREQ=DAILY;INTERVAL=2", "FREQ=MONTHLY;BYMONTHDAY=15", "FREQ=HOURLY", "garbage", "FREQ=DAILY;COUNT=2;UNTIL=20261231")) {
            assertEquals(raw, ParsedRule.Custom(raw), parseRule(raw, zone))
        }
    }

    @Test
    fun buildsRules() {
        assertEquals("FREQ=DAILY", buildRule(RecurrenceForm(Freq.DAILY), false, zone))
        assertEquals("FREQ=MONTHLY;COUNT=12", buildRule(RecurrenceForm(Freq.MONTHLY, EndKind.COUNT, count = 12), false, zone))
        assertEquals("FREQ=WEEKLY;UNTIL=20261231", buildRule(RecurrenceForm(Freq.WEEKLY, EndKind.UNTIL, until = LocalDate.of(2026, 12, 31)), true, zone))
        // Timed events end on the last second of that local day, written in UTC (RFC 5545).
        assertEquals("FREQ=WEEKLY;UNTIL=20270101T025959Z", buildRule(RecurrenceForm(Freq.WEEKLY, EndKind.UNTIL, until = LocalDate.of(2026, 12, 31)), false, zone))
    }

    @Test
    fun incompleteEndsFallBackToNever() {
        assertEquals("FREQ=DAILY", buildRule(RecurrenceForm(Freq.DAILY, EndKind.COUNT, count = null), false, zone))
        assertEquals("FREQ=DAILY", buildRule(RecurrenceForm(Freq.DAILY, EndKind.UNTIL, until = null), false, zone))
        assertEquals("FREQ=DAILY", buildRule(RecurrenceForm(Freq.DAILY, EndKind.COUNT, count = 0), false, zone))
    }

    @Test
    fun roundTrip() {
        for (form in listOf(
            RecurrenceForm(Freq.YEARLY),
            RecurrenceForm(Freq.DAILY, EndKind.COUNT, count = 3),
            RecurrenceForm(Freq.WEEKLY, EndKind.UNTIL, until = LocalDate.of(2027, 3, 1)),
        )) {
            for (allDay in listOf(true, false)) {
                assertEquals(form, simple(buildRule(form, allDay, zone)))
            }
        }
    }
}
