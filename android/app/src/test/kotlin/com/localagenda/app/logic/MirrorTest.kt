package com.localagenda.app.logic

import java.time.Instant
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class MirrorTest {
    private fun ev(id: String, title: String = id, start: Long = 1_000L) = MirrorEvent(id, title, start, start + 3_600_000, false, "America/Cuiaba", null, null)

    @Test fun emptyProviderGetsEverythingInserted() {
        val plan = planEvents(emptyList(), listOf(ev("a"), ev("b")))
        assertEquals(listOf("a", "b"), plan.inserts.map { it.syncId })
        assertTrue(plan.updates.isEmpty() && plan.deletes.isEmpty())
    }

    @Test fun sameContentChangesNothing() {
        val plan = planEvents(listOf(Stored(1, ev("a")), Stored(2, ev("b"))), listOf(ev("b"), ev("a")))
        assertTrue(plan.isEmpty)
    }

    @Test fun anEditIsAnUpdateThatKeepsTheRowId() {
        val plan = planEvents(listOf(Stored(7, ev("a"))), listOf(ev("a", title = "renamed")))
        assertEquals(listOf(Stored(7L, ev("a", title = "renamed"))), plan.updates)
        assertTrue(plan.inserts.isEmpty() && plan.deletes.isEmpty())
    }

    @Test fun whatIsNoLongerWantedIsDeleted() {
        val plan = planEvents(listOf(Stored(1, ev("a")), Stored(2, ev("gone"))), listOf(ev("a")))
        assertEquals(listOf(2L), plan.deletes)
        assertTrue(plan.inserts.isEmpty() && plan.updates.isEmpty())
    }

    @Test fun duplicateRowsInTheProviderKeepOnlyTheFirst() {
        val plan = planEvents(listOf(Stored(1, ev("a")), Stored(2, ev("a")), Stored(3, ev("a", title = "x"))), listOf(ev("a")))
        assertEquals(listOf(2L, 3L), plan.deletes)
        assertTrue(plan.inserts.isEmpty() && plan.updates.isEmpty())
    }

    @Test fun aWantedKeyTwiceIsInsertedOnce() {
        val plan = planEvents(emptyList(), listOf(ev("a", title = "first"), ev("a", title = "second")))
        assertEquals(listOf("first"), plan.inserts.map { it.title })
    }

    @Test fun mixedChangesInOnePlan() {
        val plan = planEvents(listOf(Stored(1, ev("keep")), Stored(2, ev("edit")), Stored(3, ev("drop"))), listOf(ev("keep"), ev("edit", start = 9_000), ev("new")))
        assertEquals(listOf("new"), plan.inserts.map { it.syncId })
        assertEquals(listOf(2L), plan.updates.map { it.id })
        assertEquals(listOf(3L), plan.deletes)
    }

    @Test fun calendarsMatchByKeyAndUpdateNameAndColor() {
        val have = listOf(Stored(10, MirrorCalendar("k1", "Work", 0xFF336699.toInt())), Stored(11, MirrorCalendar("k2", "Old", 0)))
        val want = listOf(MirrorCalendar("k1", "Job", 0xFF336699.toInt()), MirrorCalendar("k3", "Home", 0))
        val plan = planCalendars(have, want)
        assertEquals(listOf("k3"), plan.inserts.map { it.key })
        assertEquals(listOf(Stored(10L, MirrorCalendar("k1", "Job", 0xFF336699.toInt()))), plan.updates)
        assertEquals(listOf(11L), plan.deletes)
    }

    @Test fun timedOccurrenceKeepsItsInstantsAndZone() {
        val e = mirrorEvent("u1", "Dentist", false, "", "", 5_000, 8_000, "  ", "", "America/Cuiaba")
        assertEquals(MirrorEvent("u1@5000", "Dentist", 5_000, 8_000, false, "America/Cuiaba", null, null), e)
    }

    @Test fun anEndBeforeTheStartBecomesAnInstant() {
        val e = mirrorEvent("u1", "x", false, "", "", 5_000, 1_000, null, null, "UTC")
        assertEquals(5_000L, e?.endMs)
    }

    @Test fun allDayIsStoredAtUtcMidnights() {
        val e = mirrorEvent("u2", "Trip", true, "2026-12-24", "2026-12-26", 123, 456, "Beach", "bring towels", "America/Cuiaba")
        val day24 = Instant.parse("2026-12-24T00:00:00Z").toEpochMilli()
        assertEquals(MirrorEvent("u2@$day24", "Trip", day24, Instant.parse("2026-12-26T00:00:00Z").toEpochMilli(), true, "UTC", "Beach", "bring towels"), e)
    }

    @Test fun allDayWithoutAUsableEndLastsOneDay() {
        val e = mirrorEvent("u3", "x", true, "2026-12-24", "2026-12-24", 0, 0, null, null, "UTC")
        assertEquals(Instant.parse("2026-12-25T00:00:00Z").toEpochMilli(), e?.endMs)
    }

    @Test fun anUnreadableAllDayDateIsLeftOut() {
        assertNull(mirrorEvent("u4", "x", true, "soon", "", 0, 0, null, null, "UTC"))
    }

    @Test fun theWindowCoversThePastTwoMonthsAndTheNextYear() {
        val now = Instant.parse("2026-12-03T12:00:00Z").toEpochMilli()
        val w = mirrorWindow(now)
        assertEquals(Instant.parse("2026-10-04T12:00:00Z").toEpochMilli(), w.fromMs)
        assertEquals(Instant.parse("2027-12-04T12:00:00Z").toEpochMilli(), w.toMs)
    }

    @Test fun colorsParseToOpaqueArgb() {
        assertEquals(0xFF336699.toInt(), colorArgb("#336699"))
        assertEquals(0xFF336699.toInt(), colorArgb("80336699"))
        assertNull(colorArgb("blue"))
        assertNull(colorArgb(null))
        assertNull(colorArgb("#12345"))
    }
}
