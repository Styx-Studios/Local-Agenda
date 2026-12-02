package com.localagenda.app.logic

/** The colors offered for a calendar (also the fallback palette). */
val CALENDAR_COLORS = listOf("#4F46E5", "#0B8F6B", "#D97706", "#DC2626", "#9333EA", "#0891B2", "#DB2777", "#65A30D")

/** A stable color for a calendar that has none of its own, so two such calendars differ in the views. */
fun fallbackColor(calendarKey: String): String = CALENDAR_COLORS[(calendarKey.hashCode() and Int.MAX_VALUE) % CALENDAR_COLORS.size]
