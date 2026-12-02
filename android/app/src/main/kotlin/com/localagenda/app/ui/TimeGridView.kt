package com.localagenda.app.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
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
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.localagenda.app.AgendaViewModel
import com.localagenda.app.MainState
import com.localagenda.app.R
import com.localagenda.app.logic.DateRange
import com.localagenda.app.logic.Occ
import com.localagenda.app.logic.groupByDay
import com.localagenda.app.logic.initialGridHour
import com.localagenda.app.logic.segmentOn
import java.time.DayOfWeek
import java.time.LocalDate
import java.time.ZonedDateTime

/** Day, 3-day and week: one column per day, an all-day strip on top and the hours below. */
@Composable
fun TimeGridView(vm: AgendaViewModel, s: MainState, range: DateRange) {
    val zone = vm.zoneId
    val days = range.days
    val grouped = remember(s.occurrences, range) { groupByDay(s.occurrences, range, zone) }
    val today = LocalDate.now(zone)
    val locale = currentLocale()
    Column(Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxWidth().padding(top = 2.dp)) {
            Spacer(Modifier.width(GUTTER))
            for (d in days) DayHeader(d, d == today, locale, Modifier.weight(1f).clickable { vm.openDay(d) })
        }
        AllDayStrip(vm, s, days, grouped)
        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
        val hourPx = with(LocalDensity.current) { HOUR_HEIGHT.roundToPx() }
        val firstMinute = days.flatMap { d -> grouped[d].orEmpty().mapNotNull { segmentOn(it, d, zone)?.startMin } }.minOrNull()
        val now = ZonedDateTime.now(zone).takeIf { today in days }?.let { it.hour * 60 + it.minute }
        val scroll = rememberScrollState()
        // Open an hour before the first event (or now, when today is in view); again whenever the range changes.
        LaunchedEffect(range, firstMinute != null) { scroll.scrollTo(hourPx * initialGridHour(firstMinute, now)) }
        Row(Modifier.weight(1f).verticalScroll(scroll)) {
            HourGutter(locale)
            for (d in days) {
                val weekend = d.dayOfWeek == DayOfWeek.SATURDAY || d.dayOfWeek == DayOfWeek.SUNDAY
                DayColumn(vm, s, d, grouped[d].orEmpty().filter { !it.rec.allDay }, zone, d == today, weekend, Modifier.weight(1f))
            }
        }
    }
}

@Composable
private fun DayHeader(d: LocalDate, isToday: Boolean, locale: java.util.Locale, modifier: Modifier) {
    Column(modifier.padding(vertical = 4.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Text(
            formatWeekday(d, locale).uppercase(locale), style = MaterialTheme.typography.labelSmall,
            color = if (isToday) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Text(
            d.dayOfMonth.toString(), style = MaterialTheme.typography.titleMedium,
            color = if (isToday) MaterialTheme.colorScheme.onPrimary else MaterialTheme.colorScheme.onSurface, textAlign = TextAlign.Center,
            modifier = Modifier.clip(CircleShape).background(if (isToday) MaterialTheme.colorScheme.primary else Color.Transparent).padding(horizontal = 9.dp, vertical = 3.dp),
        )
    }
}

@Composable
private fun AllDayStrip(vm: AgendaViewModel, s: MainState, days: List<LocalDate>, grouped: Map<LocalDate, List<Occ>>) {
    if (days.none { d -> grouped[d].orEmpty().any { it.rec.allDay } }) return
    Row(Modifier.fillMaxWidth().padding(bottom = 4.dp)) {
        Spacer(Modifier.width(GUTTER))
        for (d in days) {
            val items = grouped[d].orEmpty().filter { it.rec.allDay }
            Column(Modifier.weight(1f).padding(horizontal = 1.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                for (o in items.take(3)) EventChip(o.rec.title, parseColor(s.colorOf(o.calendar))) { vm.openOccurrence(o) }
                if (items.size > 3) Text("+${items.size - 3}", style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
    }
}

@Composable
private fun EventChip(title: String, color: Color, onClick: () -> Unit) {
    Text(
        title.ifBlank { stringResource(R.string.no_title) }, color = onCalendarColor(color), fontSize = 11.sp, maxLines = 1, overflow = TextOverflow.Ellipsis,
        modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(5.dp)).background(color).clickable(onClick = onClick).padding(horizontal = 5.dp, vertical = 2.dp),
    )
}
