package com.localagenda.app.logic

enum class ReminderUnit(val minutes: Int) { MINUTES(1), HOURS(60), DAYS(1440), WEEKS(10080) }

enum class Before { AT, BEFORE, AFTER }

/** A reminder offset the way people say it: "2 hours before". */
data class ReminderParts(val timing: Before, val value: Int, val unit: ReminderUnit)

/** Minutes before the start offered as quick picks (0 = at the start). */
val REMINDER_PRESETS = listOf(0, 5, 10, 15, 30, 60, 120, 1440, 2880, 10080)

/** [minutes] before the start (negative: after) as the biggest unit that divides it exactly. */
fun partsOf(minutes: Int): ReminderParts {
    if (minutes == 0) return ReminderParts(Before.AT, 0, ReminderUnit.MINUTES)
    val magnitude = kotlin.math.abs(minutes)
    val unit = ReminderUnit.entries.reversed().first { magnitude % it.minutes == 0 }
    return ReminderParts(if (minutes > 0) Before.BEFORE else Before.AFTER, magnitude / unit.minutes, unit)
}

fun minutesOf(value: Int, unit: ReminderUnit): Int = value * unit.minutes

/** The list with [minutes] added once, sorted. */
fun withReminder(list: List<Int>, minutes: Int): List<Int> = (list + minutes).distinct().sorted()

fun withoutReminder(list: List<Int>, minutes: Int): List<Int> = list.filter { it != minutes }
