package com.localagenda.app.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.localagenda.app.AgendaViewModel
import com.localagenda.app.MainState
import com.localagenda.app.R
import com.localagenda.app.logic.DateRange
import com.localagenda.app.logic.Occ
import com.localagenda.app.logic.groupByDay
import com.localagenda.app.logic.layoutColumns
import com.localagenda.app.logic.segmentOn
import androidx.compose.ui.res.stringResource
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId

private val HOUR_HEIGHT = 52.dp
private val GUTTER = 60.dp
private const val FIRST_VISIBLE_HOUR = 7

/** Day, 3-day and week: one column per day, an all-day strip on top and the hours below. */
@Composable
fun TimeGridView(vm: AgendaViewModel, s: MainState, range: DateRange) {
    val zone = vm.zoneId
    val days = range.days
    val grouped = remember(s.occurrences, range) { groupByDay(s.occurrences, range, zone) }
    val today = LocalDate.now(zone)
    val locale = currentLocale()
    Column(Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxWidth()) {
            Spacer(Modifier.width(GUTTER))
            for (d in days) {
                Column(Modifier.weight(1f).clickable { vm.openDay(d) }.padding(vertical = 4.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                    Text(formatWeekday(d, locale), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    val isToday = d == today
                    Text(
                        d.dayOfMonth.toString(),
                        style = MaterialTheme.typography.titleSmall,
                        color = if (isToday) MaterialTheme.colorScheme.onPrimary else MaterialTheme.colorScheme.onSurface,
                        textAlign = TextAlign.Center,
                        modifier = Modifier.clip(CircleShape).background(if (isToday) MaterialTheme.colorScheme.primary else Color.Transparent).padding(horizontal = 8.dp, vertical = 2.dp),
                    )
                }
            }
        }
        AllDayStrip(vm, s, days, grouped)
        HorizontalDivider()
        val hourPx = with(LocalDensity.current) { HOUR_HEIGHT.roundToPx() }
        // Start at 7:00, or an hour before the first event when that is earlier.
        val firstHour = days.flatMap { d -> grouped[d].orEmpty().mapNotNull { segmentOn(it, d, zone)?.startMin } }.minOrNull()?.div(60) ?: FIRST_VISIBLE_HOUR
        val scroll = rememberScrollState(initial = hourPx * maxOf(0, minOf(FIRST_VISIBLE_HOUR, firstHour - 1)))
        Row(Modifier.weight(1f).verticalScroll(scroll)) {
            HourGutter(vm.zoneId, locale)
            for (d in days) DayColumn(vm, s, d, grouped[d].orEmpty().filter { !it.rec.allDay }, zone, d == today, Modifier.weight(1f))
        }
    }
}

@Composable
private fun AllDayStrip(vm: AgendaViewModel, s: MainState, days: List<LocalDate>, grouped: Map<LocalDate, List<Occ>>) {
    if (days.none { d -> grouped[d].orEmpty().any { it.rec.allDay } }) return
    Row(Modifier.fillMaxWidth().padding(bottom = 4.dp)) {
        Spacer(Modifier.width(GUTTER))
        for (d in days) {
            val items = grouped[d].orEmpty().filter { it.rec.allDay }
            Column(Modifier.weight(1f).padding(horizontal = 1.dp), verticalArrangement = androidx.compose.foundation.layout.Arrangement.spacedBy(2.dp)) {
                for (o in items.take(3)) EventChip(o.rec.title, parseColor(s.colorOf(o.calendar))) { vm.openOccurrence(o) }
                if (items.size > 3) Text("+${items.size - 3}", style = MaterialTheme.typography.labelSmall)
            }
        }
    }
}

@Composable
private fun EventChip(title: String, color: Color, onClick: () -> Unit) {
    Text(
        title.ifBlank { stringResource(R.string.no_title) },
        color = Color.White,
        fontSize = 11.sp,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
        modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(4.dp)).background(color).clickable(onClick = onClick).padding(horizontal = 4.dp, vertical = 1.dp),
    )
}

@Composable
private fun HourGutter(@Suppress("UNUSED_PARAMETER") zone: ZoneId, locale: java.util.Locale) {
    Column(Modifier.width(GUTTER)) {
        for (h in 0 until 24) {
            Text(
                formatTime(LocalTime.of(h, 0), locale),
                fontSize = 10.sp,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
                modifier = Modifier.height(HOUR_HEIGHT).fillMaxWidth().padding(end = 4.dp),
                textAlign = TextAlign.End,
            )
        }
    }
}

@Composable
private fun DayColumn(vm: AgendaViewModel, s: MainState, day: LocalDate, items: List<Occ>, zone: ZoneId, isToday: Boolean, modifier: Modifier) {
    val line = MaterialTheme.colorScheme.outlineVariant
    val nowLine = MaterialTheme.colorScheme.error
    val segs = remember(items, day) { items.map { segmentOn(it, day, zone) ?: com.localagenda.app.logic.Seg(0, 0) } }
    val placed = remember(segs) { layoutColumns(segs) }
    val density = LocalDensity.current
    BoxWithConstraints(
        modifier.height(HOUR_HEIGHT * 24).drawBehind {
            val hourPx = HOUR_HEIGHT.toPx()
            for (h in 0 until 24) drawLine(line, Offset(0f, h * hourPx), Offset(size.width, h * hourPx), strokeWidth = 1f)
            drawLine(line, Offset(0f, 0f), Offset(0f, size.height), strokeWidth = 1f)
            if (isToday) {
                val now = java.time.ZonedDateTime.now(zone)
                val y = (now.hour * 60 + now.minute) / 60f * hourPx
                drawLine(nowLine, Offset(0f, y), Offset(size.width, y), strokeWidth = with(density) { 2.dp.toPx() })
            }
        },
    ) {
        for (p in placed) {
            val o = items[p.index]
            val seg = segs[p.index]
            val width: Dp = maxWidth / p.cols
            Text(
                o.rec.title.ifBlank { stringResource(R.string.no_title) },
                color = Color.White,
                fontSize = 11.sp,
                lineHeight = 13.sp,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier
                    .offset(x = width * p.col, y = HOUR_HEIGHT * (seg.startMin / 60f))
                    .width(width)
                    .height(HOUR_HEIGHT * ((seg.endMin - seg.startMin) / 60f))
                    .padding(1.dp)
                    .clip(RoundedCornerShape(4.dp))
                    .background(parseColor(s.colorOf(o.calendar)))
                    .clickable { vm.openOccurrence(o) }
                    .padding(horizontal = 3.dp, vertical = 1.dp),
            )
        }
    }
}
