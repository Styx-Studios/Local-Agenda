package com.localagenda.app

import com.localagenda.app.ffi.AgendaCalendar
import com.localagenda.app.ffi.AgendaException
import com.localagenda.app.ffi.EventRec
import com.localagenda.app.ffi.ItemRec
import com.localagenda.app.ffi.TaskRec
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

/**
 * The bridge end to end: the Rust core (host build, loaded by JNA) driving a Kotlin [DirCallback].
 * The same path the app takes over SAF, minus the content resolver.
 */
class AgendaBridgeTest {
    private val zone = "America/Sao_Paulo"

    private fun event(title: String, start: String, end: String? = null) = EventRec(
        uid = "", file = null, title = title, start = start, end = end, location = null, notes = null,
        recurrence = null, exdates = emptyList(), reminders = emptyList(), cancelled = false,
        origin = null, sequence = 0u, lastModified = null,
    )

    private fun task(title: String) = TaskRec(
        uid = "", file = null, title = title, notes = null, start = null, due = null, done = false,
        completedAt = null, priority = null, recurrence = null, reminders = emptyList(), origin = null,
        sequence = 0u, lastModified = null,
    )

    @Test
    fun createSaveLoadAndExpand() {
        val dir = InMemoryDir()
        val cal = AgendaCalendar.create(dir, "tree/Work", "Work", "#336699", null)
        assertEquals("Work", cal.info().name)
        assertTrue("calendar.json is written through the callback", "calendar.json" in dir.names())

        val saved = cal.saveEvent(
            event("Standup", "2026-12-01T09:00:00[$zone]", "2026-12-01T09:30:00[$zone]").copy(recurrence = "FREQ=DAILY;COUNT=3", reminders = listOf(10)),
        )
        assertTrue(saved.uid.isNotEmpty())
        assertEquals("2026-12-01T09:00:00[$zone]", saved.start)
        assertNotNull(saved.file)
        assertTrue(saved.file!! in dir.names())

        val loaded = cal.load()
        assertEquals(1, loaded.items.size)
        assertTrue(loaded.warnings.isEmpty())

        val found = cal.eventsBetween("2026-12-01T00:00:00Z", "2026-12-10T00:00:00Z", zone)
        assertEquals(3, found.occurrences.size)
        assertEquals("2026-12-01T12:00:00Z", found.occurrences[0].start)
    }

    @Test
    fun trashRestoreAndEmptyRoundTrip() {
        val dir = InMemoryDir()
        val cal = AgendaCalendar.create(dir, "tree/Work", "Work", null, null)
        val file = cal.saveEvent(event("Gone", "2026-12-02T10:00:00Z")).file!!

        val inTrash = cal.trash(file)
        assertFalse(file in dir.names())
        assertTrue(inTrash in dir.names(".lixeira"))
        assertTrue(cal.load().items.isEmpty())

        val listed = cal.listTrash()
        assertEquals(1, listed.size)
        val item = listed[0].item
        assertTrue(item is ItemRec.Event && item.event.title == "Gone")

        assertEquals(file, cal.restore(inTrash))
        assertEquals(1, cal.load().items.size)

        cal.trash(file)
        assertEquals(1u, cal.emptyTrash())
        assertTrue(cal.listTrash().isEmpty())
    }

    @Test
    fun tasksAndAllDayEvents() {
        val cal = AgendaCalendar.create(InMemoryDir(), "tree/Home", "Home", null, null)
        cal.saveEvent(event("Holiday", "2026-12-25"))
        cal.saveTask(task("Pay rent").copy(due = "2026-12-05", priority = 1u.toUByte()))
        val found = cal.eventsBetween("2026-12-24T00:00:00Z", "2026-12-27T00:00:00Z", zone)
        assertEquals(1, found.occurrences.size)
        assertTrue(found.occurrences[0].allDay)
        val tasks = cal.tasks(false, zone)
        assertEquals(listOf("Pay rent"), tasks.map { it.title })
        assertEquals("2026-12-05", tasks[0].due)
    }

    @Test
    fun foreignFilesAndConflictsShowUp() {
        val dir = InMemoryDir()
        val cal = AgendaCalendar.create(dir, "tree/Work", "Work", null, null)
        dir.put("a.ics", ics("a", 1, "mine"))
        dir.put("a.sync-conflict-20261201-101010-ABCDEFG.ics", ics("a", 2, "theirs"))
        dir.put("broken.ics", "not a calendar")
        val loaded = cal.load()
        assertEquals(1, loaded.items.size)
        assertEquals(1, loaded.conflicts.size)
        assertTrue(loaded.warnings.isNotEmpty() && loaded.warnings.all { it.file == "broken.ics" })
        cal.resolveConflict("a", loaded.conflicts[0].suggested)
        assertTrue(cal.conflicts().isEmpty())
    }

    @Test
    fun errorsArriveAsTypedExceptions() {
        val cal = AgendaCalendar.create(InMemoryDir(), "tree/Work", "Work", null, null)
        try {
            cal.saveEvent(event("x", "next tuesday"))
            fail("a bad time must be refused")
        } catch (e: AgendaException.Invalid) {
            assertTrue(e.reason.contains("next tuesday"))
        }
        try {
            cal.trash("missing.ics")
            fail("a missing file must be NotFound")
        } catch (e: AgendaException.NotFound) {
            // expected: the callback's NotFound kept its kind across both boundaries
        }
    }

    @Test
    fun aSubscriptionIsFilledKeptOnFailureAndReadOnly() {
        val dir = InMemoryDir()
        val cal = AgendaCalendar.createSubscription(dir, "tree/Holidays", "Holidays", null, "webcal://example.org/h.ics", 360u, null)
        val info = cal.info()
        assertTrue(info.readOnly)
        assertEquals("https://example.org/h.ics", info.subscriptionUrl)
        val now = 1_796_000_000L
        assertTrue(cal.refreshDue(now))
        cal.applySubscription(ics("xmas", 0, "Christmas"), now)
        assertEquals(1, cal.load().items.size)
        assertFalse(cal.refreshDue(now + 60))
        try {
            cal.applySubscription("<html>captive portal</html>", now + 60)
            fail("a page that is not a calendar must be refused")
        } catch (e: AgendaException.Invalid) {
            // expected: nothing was touched
        }
        cal.subscriptionFailed("offline", now + 60)
        assertEquals(1, cal.load().items.size)
        val status = cal.subscriptionStatus()
        assertEquals(now, status.lastSuccess)
        assertEquals("offline", status.lastError)
        try {
            cal.saveTask(task("Mine"))
            fail("a subscription takes no changes")
        } catch (e: AgendaException.Refused) {
            assertTrue(e.reason.contains("subscription"))
        }
    }

    @Test
    fun aReadOnlyCalendarRefusesChangesUntilItIsWritableAgain() {
        val cal = AgendaCalendar.create(InMemoryDir(), "tree/Shared", "Shared", null, null)
        assertTrue(cal.setReadOnly(true).readOnly)
        try {
            cal.saveEvent(event("Lunch", "2026-12-02T12:00:00Z"))
            fail("a read-only calendar takes no changes")
        } catch (e: AgendaException.Refused) {
            assertTrue(e.reason.contains("read-only"))
        }
        assertFalse(cal.setReadOnly(false).readOnly)
        assertNotNull(cal.saveEvent(event("Lunch", "2026-12-02T12:00:00Z")).file)
    }

    private fun ics(uid: String, sequence: Int, title: String) =
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:$uid\r\nDTSTAMP:20261201T000000Z\r\n" +
            "DTSTART:20261203T100000Z\r\nSEQUENCE:$sequence\r\nSUMMARY:$title\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
}
