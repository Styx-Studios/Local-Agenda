package com.localagenda.app.logic

import java.time.LocalTime
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.Locale

/**
 * A time of day as the user wants to read it: [is24] true gives 24-hour ("14:05"), false 12-hour ("2:05 PM"),
 * null the locale's own short style (before the system setting is known).
 */
fun formatClock(t: LocalTime, locale: Locale, is24: Boolean?): String = when (is24) {
    true -> DateTimeFormatter.ofPattern("HH:mm", locale).format(t)
    false -> DateTimeFormatter.ofPattern("h:mm a", locale).format(t)
    null -> DateTimeFormatter.ofLocalizedTime(FormatStyle.SHORT).withLocale(locale).format(t)
}
