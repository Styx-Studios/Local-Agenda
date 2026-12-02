package com.localagenda.app.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.localagenda.app.R
import com.localagenda.app.logic.formatClock
import com.localagenda.app.ffi.OccurrenceRec
import com.localagenda.app.logic.DateRange
import com.localagenda.app.logic.ViewMode
import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.Locale

/** The locale the UI is shown in now (the per-app language choice included). */
@Composable
fun currentLocale(): Locale = LocalConfiguration.current.locales[0] ?: Locale.getDefault()

fun formatTime(t: LocalTime, locale: Locale): String = formatClock(t, locale, ClockStyle.is24)

fun formatDateLong(d: LocalDate, locale: Locale): String = DateTimeFormatter.ofPattern("EEE, d MMM yyyy", locale).format(d)

fun formatDateShort(d: LocalDate, locale: Locale): String = DateTimeFormatter.ofLocalizedDate(FormatStyle.MEDIUM).withLocale(locale).format(d)

fun formatDayHeader(d: LocalDate, locale: Locale): String = DateTimeFormatter.ofPattern("EEEE, d MMMM", locale).format(d)

fun formatWeekday(d: LocalDate, locale: Locale): String = DateTimeFormatter.ofPattern("EEE", locale).format(d)

/** The title above a view: the month, the day, or the span of days. */
fun rangeTitle(mode: ViewMode, anchor: LocalDate, range: DateRange, locale: Locale): String = when (mode) {
    ViewMode.MONTH -> DateTimeFormatter.ofPattern("LLLL yyyy", locale).format(anchor).replaceFirstChar { it.titlecase(locale) }
    ViewMode.DAY -> formatDateLong(anchor, locale)
    else -> {
        val last = range.endExclusive.minusDays(1)
        val short = DateTimeFormatter.ofPattern("d MMM", locale)
        if (range.start.year == last.year) "${short.format(range.start)} – ${short.format(last)} ${last.year}" else "${formatDateShort(range.start, locale)} – ${formatDateShort(last, locale)}"
    }
}

/** "09:00 – 10:30" for a timed occurrence (in [zone]); the all-day label otherwise. */
@Composable
fun occurrenceTime(o: OccurrenceRec, zone: ZoneId, locale: Locale): String {
    if (o.allDay) return stringResource(R.string.all_day)
    val start = Instant.ofEpochMilli(o.startMs).atZone(zone)
    if (o.endMs <= o.startMs) return formatTime(start.toLocalTime(), locale)
    val end = Instant.ofEpochMilli(o.endMs).atZone(zone)
    return "${formatTime(start.toLocalTime(), locale)} – ${formatTime(end.toLocalTime(), locale)}"
}

@Composable
fun ColorDot(color: Color, size: Dp = 12.dp, modifier: Modifier = Modifier) {
    Box(modifier.size(size).clip(CircleShape).background(color))
}

/** A due date in a chip: weekday, day and month ("Tue, 8 Dec"). */
fun formatDueDate(d: LocalDate, locale: Locale): String = DateTimeFormatter.ofPattern("EEE, d MMM", locale).format(d)

/** The system 12h\/24h choice, set once per composition at the root so every [formatTime] follows it. */
object ClockStyle {
    @Volatile
    var is24: Boolean? = null
}
