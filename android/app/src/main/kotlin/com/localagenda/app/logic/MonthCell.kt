package com.localagenda.app.logic

/** How a month cell shows its events: [visible] chips and, when some do not fit, a "+[overflow]" line. */
data class MonthCell(val visible: Int, val overflow: Int)

/**
 * Chips that fit in a cell of [capacity] lines for [count] events. When they do not all fit, the last
 * line is taken by the "+N" marker, so one chip fewer is shown (never fewer than one when there is room for one).
 */
fun monthCell(count: Int, capacity: Int): MonthCell {
    val cap = maxOf(capacity, 0)
    if (count <= 0) return MonthCell(0, 0)
    if (count <= cap) return MonthCell(count, 0)
    val shown = maxOf(cap - 1, 0)
    return MonthCell(shown, count - shown)
}
