package com.localagenda.app.logic

import com.localagenda.app.InMemoryDir
import com.localagenda.app.ffi.AgendaCalendar
import com.localagenda.app.ffi.EventRec
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ScheduleTest {
    private val now = 1_000_000_000_000L

    private fun src(uid: String, startMin: Long, vararg reminders: Int, ring: Boolean = false, cal: String = "c1") =
        ReminderSource(cal, "Cal", ring, uid, "Event $uid", now + startMin * MINUTE_MS, false, reminders.toList())

    @Test
    fun picksFutureRemindersInOrder() {
        val plan = planReminders(listOf(src("a", 60, 10, 30), src("b", 20, 5), src("c", 5, 10)), now)
        // c: 10 min before a start in 5 min is already past; the others sort by time.
        assertEquals(listOf("b", "a", "a"), plan.map { it.uid })
        assertEquals(listOf(15L, 30L, 50L), plan.map { (it.at - now) / MINUTE_MS })
    }

    @Test
    fun reminderAfterTheStartCountsAndDuplicatesCollapse() {
        val plan = planReminders(listOf(src("a", 10, -5, 0, 0)), now)
        assertEquals(listOf(10L, 15L), plan.map { (it.at - now) / MINUTE_MS })
    }

    @Test
    fun horizonAndCap() {
        val far = src("far", 8L * 24 * 60, 0)
        assertTrue(planReminders(listOf(far), now).isEmpty())
        val many = (1..300).map { src("e$it", it.toLong(), 0) }
        val plan = planReminders(many, now)
        assertEquals(SCHEDULE_CAP, plan.size)
        assertEquals("e1", plan.first().uid)
        assertEquals("e200", plan.last().uid)
    }

    @Test
    fun ringFlagComesFromTheCalendar() {
        val plan = planReminders(listOf(src("a", 10, 0, ring = true), src("b", 10, 0, ring = false)), now)
        assertEquals(mapOf("a" to true, "b" to false), plan.associate { it.uid to it.ring })
    }

    @Test
    fun mergeKeepsSnoozeAndMissedButReplacesEventReminders() {
        val fresh = planReminders(listOf(src("new", 30, 0)), now)
        val stale = planReminders(listOf(src("old", 40, 0)), now - MINUTE_MS)
        val snooze = snoozed(stale[0], now)
        val missed = stale[0].copy(id = "missed", at = now - 10 * MINUTE_MS)
        val tooOld = stale[0].copy(id = "tooold", at = now - 2 * MISSED_GRACE_MS)
        val merged = mergeSchedule(fresh, stale + snooze + missed + tooOld, now)
        assertEquals(setOf("missed", snooze.id, fresh[0].id), merged.map { it.id }.toSet())
        assertEquals(merged.sortedBy { it.at }, merged)
    }

    @Test
    fun splitDueFiresMissedAndDropsAncient() {
        val a = planReminders(listOf(src("a", 30, 0)), now)[0]
        val due = a.copy(id = "due", at = now - 3 * MINUTE_MS)
        val ancient = a.copy(id = "ancient", at = now - 3 * MISSED_GRACE_MS)
        val split = splitDue(listOf(ancient, due, a), now)
        assertEquals(listOf("due"), split.fire.map { it.id })
        assertEquals(listOf(a.id), split.rest.map { it.id })
        assertTrue(isLate(due.at, now))
        assertFalse(isLate(now - MINUTE_MS, now))
    }

    @Test
    fun snoozeIsTenMinutesAhead() {
        val a = planReminders(listOf(src("a", 30, 0, ring = true)), now)[0]
        val s = snoozed(a, now)
        assertEquals(now + SNOOZE_MS, s.at)
        assertEquals(AlarmKind.SNOOZE, s.kind)
        assertTrue(s.ring)
    }

    @Test
    fun codecRoundTripsAndSkipsGarbage() {
        val list = planReminders(listOf(src("a", 30, 0, 10, ring = true)), now)
        assertEquals(list, decodeSchedule(encodeSchedule(list)))
        assertTrue(decodeSchedule("not json").isEmpty())
        assertEquals(1, decodeSchedule("""[{"nope":1},{"id":"x","at":5,"kind":"TEST"}]""").size)
        val late = listOf(LateFire("t", 1, 2))
        assertEquals(late, decodeLate(encodeLate(late)))
    }

    /** A zone change recomputes: an all-day event's midnight (and so its reminders) moves with the zone. */
    @Test
    fun zoneChangeMovesAllDayReminders() {
        val cal = AgendaCalendar.create(InMemoryDir(), "tree/Z", "Z", null, null)
        val saved = cal.saveEvent(
            EventRec(
                uid = "", file = null, title = "Holiday", start = "2026-12-24", end = "2026-12-25", location = null, notes = null,
                recurrence = null, exdates = emptyList(), reminders = listOf(0), cancelled = false,
                origin = null, sequence = 0u, lastModified = null,
            ),
        )
        fun plan(zone: String): List<Alarm> {
            val occ = cal.eventsBetween("2026-12-20T00:00:00Z", "2026-12-30T00:00:00Z", zone).occurrences
            val sources = occ.map { ReminderSource("z", "Z", false, it.uid, it.title, it.startMs, it.allDay, saved.reminders) }
            return planReminders(sources, java.time.Instant.parse("2026-12-20T00:00:00Z").toEpochMilli(), HORIZON_MS * 2)
        }
        val sp = plan("America/Sao_Paulo")
        val tokyo = plan("Asia/Tokyo")
        assertEquals(1, sp.size)
        assertEquals(1, tokyo.size)
        // Tokyo is 12 hours ahead of Sao Paulo (-03): its midnight comes 12 hours earlier.
        assertEquals(12L * 60 * MINUTE_MS, sp[0].at - tokyo[0].at)
    }
}
