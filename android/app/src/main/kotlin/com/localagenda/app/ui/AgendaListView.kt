package com.localagenda.app.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.localagenda.app.AgendaViewModel
import com.localagenda.app.MainState
import com.localagenda.app.R
import com.localagenda.app.logic.DateRange
import com.localagenda.app.logic.Occ
import com.localagenda.app.logic.groupByDay
import java.time.LocalDate

/** The agenda: the next 30 days as a list grouped by day (the default view). */
@Composable
fun AgendaListView(vm: AgendaViewModel, s: MainState, range: DateRange) {
    val locale = currentLocale()
    val grouped = remember(s.occurrences, range) { groupByDay(s.occurrences, range, vm.zoneId) }
    val today = LocalDate.now(vm.zoneId)
    if (grouped.isEmpty()) {
        Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { Text(stringResource(R.string.empty_agenda), color = MaterialTheme.colorScheme.onSurfaceVariant) }
        return
    }
    LazyColumn(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(2.dp)) {
        for ((day, list) in grouped) {
            item(key = "h$day") {
                Row(Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 16.dp, bottom = 4.dp)) {
                    Text(
                        formatDayHeader(day, locale).replaceFirstChar { it.titlecase(locale) },
                        style = MaterialTheme.typography.titleSmall,
                        color = if (day == today) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface,
                        modifier = Modifier.weight(1f),
                    )
                    if (day == today) Text(stringResource(R.string.today), style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.primary)
                }
            }
            items(list, key = { "$day|${it.calendar}|${it.rec.uid}|${it.rec.startMs}" }) { o -> OccurrenceRow(vm, s, o) }
        }
    }
}

@Composable
private fun OccurrenceRow(vm: AgendaViewModel, s: MainState, o: Occ) {
    val locale = currentLocale()
    Row(
        Modifier.fillMaxWidth().clickable { vm.openOccurrence(o) }.padding(horizontal = 16.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        ColorDot(parseColor(s.colorOf(o.calendar)), 12.dp)
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text(o.rec.title.ifBlank { stringResource(R.string.no_title) }, style = MaterialTheme.typography.bodyLarge, maxLines = 2)
            Text(occurrenceTime(o.rec, vm.zoneId, locale), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            o.rec.location?.takeIf { it.isNotBlank() }?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1) }
            o.rec.origin?.takeIf { it.isNotBlank() }?.let { Text(stringResource(R.string.created_by, it), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.tertiary) }
        }
        if (s.selected == com.localagenda.app.data.CalendarStore.ALL) {
            Text(s.nameOf(o.calendar), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1)
        }
    }
}
