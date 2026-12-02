package com.localagenda.app.logic

import java.time.LocalDate

/** The sections of the task list, in the order they are shown. */
enum class TaskBucket { OVERDUE, TODAY, UPCOMING, NO_DATE, DONE }

data class TaskGroup<T>(val bucket: TaskBucket, val items: List<T>)

/** Which section a task belongs to. A done task is always in [TaskBucket.DONE], whatever its date. */
fun bucketOf(due: LocalDate?, done: Boolean, today: LocalDate): TaskBucket = when {
    done -> TaskBucket.DONE
    due == null -> TaskBucket.NO_DATE
    due < today -> TaskBucket.OVERDUE
    due == today -> TaskBucket.TODAY
    else -> TaskBucket.UPCOMING
}

/**
 * Tasks split into the sections, empty ones left out. Dated sections are ordered by due date (the oldest
 * overdue first); undated and done tasks keep the order they came in.
 */
fun <T> groupTasks(items: List<T>, today: LocalDate, due: (T) -> LocalDate?, done: (T) -> Boolean): List<TaskGroup<T>> {
    val by = items.groupBy { bucketOf(due(it), done(it), today) }
    return TaskBucket.entries.mapNotNull { b ->
        val list = by[b] ?: return@mapNotNull null
        val ordered = if (b == TaskBucket.OVERDUE || b == TaskBucket.TODAY || b == TaskBucket.UPCOMING) list.sortedBy { due(it) } else list
        TaskGroup(b, ordered)
    }
}
