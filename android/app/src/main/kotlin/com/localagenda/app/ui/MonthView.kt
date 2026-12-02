package com.localagenda.app.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.combinedClickable
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.localagenda.app.AgendaViewModel
import com.localagenda.app.MainState
import com.localagenda.app.logic.DateRange
import com.localagenda.app.logic.Occ
import com.localagenda.app.logic.groupByDay
import com.localagenda.app.logic.monthCell
import java.time.DayOfWeek
import java.time.LocalDate

private val DAY_NUMBER_HEIGHT = 26.dp
private val CHIP_HEIGHT = 15.dp
private val CHIP_GAP = 2.dp

/** A month grid of whole weeks: up to a few title chips per day in the calendar's color, "+N" for the rest; a tap opens the day. */
@Composable
fun MonthView(vm: AgendaViewModel, s: MainState, range: DateRange) {
    val zone = vm.zoneId
    val locale = currentLocale()
    val grouped = remember(s.occurrences, range) { groupByDay(s.occurrences, range, zone) }
    val today = LocalDate.now(zone)
    val weeks = range.days.chunked(7)
    Column(Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxWidth().padding(bottom = 4.dp)) {
            for (d in weeks.first()) {
                Text(formatWeekday(d, locale).uppercase(locale), Modifier.weight(1f), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = TextAlign.Center)
            }
        }
        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
        for (week in weeks) {
            Row(Modifier.weight(1f).fillMaxWidth()) {
                for (day in week) DayCell(vm, s, day, grouped[day].orEmpty(), day == today, Modifier.weight(1f))
            }
            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.5f))
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun DayCell(vm: AgendaViewModel, s: MainState, day: LocalDate, items: List<Occ>, isToday: Boolean, modifier: Modifier) {
    val inMonth = day.month == s.anchor.month
    val weekend = day.dayOfWeek == DayOfWeek.SATURDAY || day.dayOfWeek == DayOfWeek.SUNDAY
    val tint = weekendTint()
    val haptic = LocalHapticFeedback.current
    BoxWithConstraints(
        modifier.fillMaxSize()
            .background(if (weekend) tint else Color.Transparent)
            .combinedClickable(onClick = { vm.openDay(day) }, onLongClick = { haptic.performHapticFeedback(HapticFeedbackType.LongPress); vm.newEvent(day) })
            .semantics { contentDescription = "${formatDateLong(day, java.util.Locale.getDefault())}, ${items.size}" },
    ) {
        val capacity = ((maxHeight - DAY_NUMBER_HEIGHT - 2.dp) / (CHIP_HEIGHT + CHIP_GAP)).toInt().coerceIn(0, 4)
        val cell = monthCell(items.size, capacity)
        Column(Modifier.fillMaxSize().padding(horizontal = 2.dp, vertical = 2.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            Text(
                day.dayOfMonth.toString(),
                style = MaterialTheme.typography.labelMedium,
                color = when {
                    isToday -> MaterialTheme.colorScheme.onPrimary
                    inMonth -> MaterialTheme.colorScheme.onSurface
                    else -> MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.5f)
                },
                modifier = Modifier.padding(bottom = 2.dp).clip(CircleShape).background(if (isToday) MaterialTheme.colorScheme.primary else Color.Transparent).padding(horizontal = 7.dp, vertical = 2.dp),
            )
            Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(CHIP_GAP)) {
                for (o in items.take(cell.visible)) TitleChip(o, parseColor(s.colorOf(o.calendar)), dim = !inMonth)
                if (cell.overflow > 0) {
                    Text("+${cell.overflow}", fontSize = 10.sp, lineHeight = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(start = 2.dp))
                }
            }
        }
    }
}

/** An all-day event is a filled chip; a timed one is a tinted chip, so the day's rhythm still reads. */
@Composable
private fun TitleChip(o: Occ, color: Color, dim: Boolean) {
    val fill = if (o.rec.allDay) color else color.copy(alpha = chipTintAlpha())
    val text = if (o.rec.allDay) onCalendarColor(color) else MaterialTheme.colorScheme.onSurface
    Text(
        o.rec.title.ifBlank { "·" }, color = text, fontSize = 10.sp, lineHeight = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis,
        modifier = Modifier.fillMaxWidth().height15().clip(RoundedCornerShape(3.dp)).background(if (dim) fill.copy(alpha = fill.alpha * 0.6f) else fill).padding(horizontal = 3.dp),
    )
}

private fun Modifier.height15(): Modifier = this.then(Modifier.height(CHIP_HEIGHT))
