package com.localagenda.app.logic

/** The hour the time grid scrolls to when it opens used to be fixed; this picks it. */
const val DEFAULT_GRID_HOUR = 7

/**
 * The first hour to show: one hour before the earliest of the first timed event and "now" (when today is in view),
 * never before midnight and never so late that the last hours cannot fill the screen (at most [maxHour]).
 * With neither, [DEFAULT_GRID_HOUR].
 */
fun initialGridHour(firstEventMinute: Int?, nowMinute: Int?, maxHour: Int = 17): Int {
    val anchor = listOfNotNull(firstEventMinute, nowMinute).minOrNull() ?: return DEFAULT_GRID_HOUR
    return (anchor / 60 - 1).coerceIn(0, maxHour)
}
