package com.localagenda.app.ui

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Place
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.localagenda.app.AgendaViewModel
import com.localagenda.app.MainState
import com.localagenda.app.R
import com.localagenda.app.data.CalendarStore
import com.localagenda.app.logic.DateRange
import com.localagenda.app.logic.Occ
import com.localagenda.app.logic.groupByDay
import java.time.Instant
import java.time.LocalDate

/** The agenda: the next 30 days as a list grouped by day (the default view), with sticky day headers. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun AgendaListView(vm: AgendaViewModel, s: MainState, range: DateRange) {
    val locale = currentLocale()
    val grouped = remember(s.occurrences, range) { groupByDay(s.occurrences, range, vm.zoneId) }
    val today = LocalDate.now(vm.zoneId)
    if (grouped.isEmpty()) {
        EmptyState(AppIcons.Event, stringResource(R.string.empty_title), stringResource(R.string.empty_agenda))
        return
    }
    LazyColumn(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        for ((day, list) in grouped) {
            stickyHeader(key = "h$day") { DayHeader(day, day == today, locale) }
            items(list, key = { "$day|${it.calendar}|${it.rec.uid}|${it.rec.startMs}" }) { o -> OccurrenceRow(vm, s, o, day == today) }
        }
        item { Spacer(Modifier.height(88.dp)) }
    }
}

/** A centered icon, a title and a hint: the look of every empty list. */
@Composable
fun EmptyState(icon: androidx.compose.ui.graphics.vector.ImageVector, title: String, hint: String) {
    Column(Modifier.fillMaxSize().padding(32.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
        Icon(icon, null, Modifier.size(56.dp), tint = MaterialTheme.colorScheme.outline)
        Spacer(Modifier.height(12.dp))
        Text(title, style = MaterialTheme.typography.titleMedium)
        Text(hint, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = TextAlign.Center)
    }
}

@Composable
private fun DayHeader(day: LocalDate, isToday: Boolean, locale: java.util.Locale) {
    val full = formatDayHeader(day, locale).replaceFirstChar { it.titlecase(locale) }
    Row(Modifier.fillMaxWidth().background(MaterialTheme.colorScheme.background).padding(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 4.dp)) {
        if (isToday) {
            Text(stringResource(R.string.today), style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.primary)
            Text("  ·  $full", style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.primary.copy(alpha = 0.75f))
        } else {
            Text(full, style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

@Composable
private fun OccurrenceRow(vm: AgendaViewModel, s: MainState, o: Occ, isToday: Boolean) {
    val locale = currentLocale()
    val zone = vm.zoneId
    val color = parseColor(s.colorOf(o.calendar))
    val past = isToday && !o.rec.allDay && o.rec.endMs.takeIf { it > o.rec.startMs }.let { (it ?: o.rec.startMs) < System.currentTimeMillis() }
    val title = o.rec.title.ifBlank { stringResource(R.string.no_title) }
    val summary = "$title, ${occurrenceTime(o.rec, zone, locale)}"
    Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp).alpha(if (past) 0.7f else 1f), verticalAlignment = Alignment.Top) {
        // Wide enough for a 12-hour time with its marker ("11:00 a. m." in Spanish).
        Column(Modifier.width(86.dp).padding(top = 10.dp, end = 10.dp), horizontalAlignment = Alignment.End) {
            if (o.rec.allDay) {
                Text(stringResource(R.string.all_day), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = TextAlign.End)
            } else {
                val start = Instant.ofEpochMilli(o.rec.startMs).atZone(zone).toLocalTime()
                Text(formatTime(start, locale), style = MaterialTheme.typography.labelLarge, maxLines = 1, softWrap = false)
                if (o.rec.endMs > o.rec.startMs) {
                    Text(formatTime(Instant.ofEpochMilli(o.rec.endMs).atZone(zone).toLocalTime(), locale), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, softWrap = false)
                }
            }
        }
        Row(
            Modifier.weight(1f).height(IntrinsicSize.Min).clip(RoundedCornerShape(12.dp)).background(MaterialTheme.colorScheme.surfaceContainerLow)
                .clickable { vm.openOccurrence(o) }.semantics(mergeDescendants = true) { contentDescription = summary },
        ) {
            Box(Modifier.width(5.dp).fillMaxHeight().background(color))
            Column(Modifier.weight(1f).padding(horizontal = 12.dp, vertical = 10.dp), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                Text(title, style = MaterialTheme.typography.bodyLarge, maxLines = 2, overflow = TextOverflow.Ellipsis)
                o.rec.location?.takeIf { it.isNotBlank() }?.let {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Icon(Icons.Filled.Place, null, Modifier.size(14.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
                        Spacer(Modifier.width(4.dp))
                        Text(it, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                }
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                    if (s.selected == CalendarStore.ALL) CalendarChip(s.nameOf(o.calendar), color)
                    o.rec.origin?.takeIf { it.isNotBlank() }?.let { Badge(stringResource(R.string.created_by, it)) }
                }
            }
        }
    }
}

/** A small pill with the calendar name, tinted by its color. */
@Composable
fun CalendarChip(name: String, color: androidx.compose.ui.graphics.Color) {
    if (name.isBlank()) return
    Row(Modifier.clip(RoundedCornerShape(50)).background(color.copy(alpha = 0.16f)).padding(horizontal = 8.dp, vertical = 2.dp), verticalAlignment = Alignment.CenterVertically) {
        ColorDot(color, 7.dp)
        Spacer(Modifier.width(5.dp))
        Text(name, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

/** A small badge, for the "Created by" origin of an agent-made event. */
@Composable
fun Badge(text: String) {
    Text(
        text, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onTertiaryContainer, maxLines = 1,
        modifier = Modifier.clip(RoundedCornerShape(50)).background(MaterialTheme.colorScheme.tertiaryContainer).padding(horizontal = 8.dp, vertical = 2.dp),
    )
}
