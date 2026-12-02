package com.localagenda.app.logic

import com.localagenda.app.ffi.TaskRec
import java.time.LocalDateTime
import java.time.ZoneId
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class TaskRemindersTest {
    private val zone = ZoneId.of("America/Cuiaba")
    private fun ms(s: String) = LocalDateTime.parse(s).atZone(zone).toInstant().toEpochMilli()

    private fun task(due: String?, done: Boolean = false, reminders: List<Int> = emptyList()) = TaskRec(
        uid = "t1", file = null, title = "Pay", notes = null, start = null, due = due, done = done,
        completedAt = null, priority = null, recurrence = null, reminders = reminders, origin = null,
        sequence = 0u, lastModified = null,
    )

    @Test fun aDateOnlyTaskIsDueAtNine() = assertEquals(ms("2026-12-10T09:00:00"), taskDueInstant("2026-12-10", zone))

    @Test fun aTimedTaskIsDueAtItsTime() = assertEquals(ms("2026-12-10T14:30:00"), taskDueInstant("2026-12-10T14:30:00", zone))

    @Test fun utcTimesAreConverted() = assertEquals(ms("2026-12-10T10:00:00"), taskDueInstant("2026-12-10T14:00:00Z", zone))

    @Test fun unreadableDueGivesNothing() = assertNull(taskDueInstant("soon", zone))

    @Test fun anOpenDatedTaskRemindsAtTheDueInstant() {
        val s = taskSources(listOf(task("2026-12-10")), "cal", "Work", false, zone).single()
        assertEquals(ms("2026-12-10T09:00:00"), s.startMs)
        assertEquals(listOf(0), s.reminders)
    }

    @Test fun ownRemindersAreKept() = assertEquals(listOf(60, 10), taskSources(listOf(task("2026-12-10", reminders = listOf(60, 10))), "c", "n", false, zone).single().reminders)

    @Test fun doneAndUndatedTasksGiveNothing() =
        assertEquals(emptyList<ReminderSource>(), taskSources(listOf(task("2026-12-10", done = true), task(null)), "c", "n", false, zone))
}
