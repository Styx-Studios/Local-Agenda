package com.localagenda.app.logic

import java.time.LocalDate
import org.junit.Assert.assertEquals
import org.junit.Test

class TaskGroupsTest {
    private data class T(val name: String, val due: LocalDate?, val done: Boolean = false)

    private val today = LocalDate.of(2026, 12, 2)
    private fun group(vararg t: T) = groupTasks(t.toList(), today, { it.due }, { it.done })

    @Test fun bucketsFollowTheDateAndTheDoneFlag() {
        assertEquals(TaskBucket.OVERDUE, bucketOf(today.minusDays(1), false, today))
        assertEquals(TaskBucket.TODAY, bucketOf(today, false, today))
        assertEquals(TaskBucket.UPCOMING, bucketOf(today.plusDays(1), false, today))
        assertEquals(TaskBucket.NO_DATE, bucketOf(null, false, today))
        assertEquals(TaskBucket.DONE, bucketOf(today.minusDays(9), true, today))
    }

    @Test fun sectionsComeInOrderAndEmptyOnesAreLeftOut() {
        val g = group(T("a", null), T("b", today.plusDays(3)), T("c", today.minusDays(2)), T("d", null, done = true))
        assertEquals(listOf(TaskBucket.OVERDUE, TaskBucket.UPCOMING, TaskBucket.NO_DATE, TaskBucket.DONE), g.map { it.bucket })
    }

    @Test fun datedSectionsAreSortedByDueDate() {
        val g = group(T("late", today.plusDays(9)), T("soon", today.plusDays(1)), T("old", today.minusDays(1)), T("older", today.minusDays(5)))
        assertEquals(listOf("older", "old"), g[0].items.map { it.name })
        assertEquals(listOf("soon", "late"), g[1].items.map { it.name })
    }

    @Test fun undatedKeepTheirOrder() {
        val g = group(T("z", null), T("a", null))
        assertEquals(listOf("z", "a"), g.single().items.map { it.name })
    }

    @Test fun noTasksNoGroups() = assertEquals(emptyList<TaskGroup<T>>(), group())
}
