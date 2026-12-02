package com.localagenda.app.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.localagenda.app.R
import com.localagenda.app.UiState
import com.localagenda.app.Upcoming
import com.localagenda.app.ffi.OccurrenceRec
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle

/** The first screen: pick a calendar folder and see what is coming in the next 30 days. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun UpcomingScreen(state: UiState, onPickFolder: () -> Unit) {
    Scaffold(topBar = { TopAppBar(title = { Text(stringResource(R.string.app_name)) }) }) { padding ->
        Column(Modifier.fillMaxSize().padding(padding).padding(horizontal = 16.dp)) {
            when (state) {
                UiState.NoFolder -> NoFolder(onPickFolder)
                UiState.Loading -> Loading()
                is UiState.Failed -> Failed(state.message, onPickFolder)
                is UiState.Ready -> Ready(state.upcoming, onPickFolder)
            }
        }
    }
}

@Composable
private fun NoFolder(onPick: () -> Unit) {
    Spacer(Modifier.height(24.dp))
    Text(stringResource(R.string.no_folder_hint), style = MaterialTheme.typography.bodyLarge)
    Spacer(Modifier.height(16.dp))
    Button(onClick = onPick) { Text(stringResource(R.string.pick_folder)) }
}

@Composable
private fun Loading() {
    Row(Modifier.padding(top = 24.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        CircularProgressIndicator()
        Text(stringResource(R.string.loading))
    }
}

@Composable
private fun Failed(message: String, onPick: () -> Unit) {
    Spacer(Modifier.height(24.dp))
    Text(stringResource(R.string.error_open, message), color = MaterialTheme.colorScheme.error)
    Spacer(Modifier.height(16.dp))
    Button(onClick = onPick) { Text(stringResource(R.string.pick_folder)) }
}

@Composable
private fun ColumnScope.Ready(upcoming: Upcoming, onPick: () -> Unit) {
    Text(upcoming.calendarName, style = MaterialTheme.typography.headlineSmall, modifier = Modifier.padding(top = 16.dp))
    Text(stringResource(R.string.upcoming_title), style = MaterialTheme.typography.titleMedium, color = MaterialTheme.colorScheme.primary)
    if (upcoming.unreadableFiles > 0) Text(stringResource(R.string.warnings_count, upcoming.unreadableFiles), style = MaterialTheme.typography.bodySmall)
    if (upcoming.conflicts > 0) Text(stringResource(R.string.conflicts_count, upcoming.conflicts), style = MaterialTheme.typography.bodySmall)
    if (upcoming.occurrences.isEmpty()) {
        Spacer(Modifier.height(16.dp))
        Text(stringResource(R.string.empty_upcoming))
    }
    LazyColumn(Modifier.weight(1f), contentPadding = PaddingValues(vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        items(upcoming.occurrences) { OccurrenceRow(it) }
    }
    OutlinedButton(onClick = onPick, modifier = Modifier.fillMaxWidth().padding(bottom = 16.dp)) { Text(stringResource(R.string.change_folder)) }
}

@Composable
private fun OccurrenceRow(o: OccurrenceRec) {
    Column(Modifier.fillMaxWidth()) {
        Text(o.title.ifBlank { "—" }, style = MaterialTheme.typography.bodyLarge)
        Text(whenText(o), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        o.location?.takeIf { it.isNotBlank() }?.let { Text(it, style = MaterialTheme.typography.bodySmall) }
    }
}

@Composable
private fun whenText(o: OccurrenceRec): String {
    val zone = ZoneId.systemDefault()
    return if (o.allDay) {
        val day = LocalDate.parse(o.start).format(DateTimeFormatter.ofLocalizedDate(FormatStyle.MEDIUM))
        "$day · ${stringResource(R.string.all_day)}"
    } else {
        Instant.ofEpochMilli(o.startMs).atZone(zone).format(DateTimeFormatter.ofLocalizedDateTime(FormatStyle.MEDIUM, FormatStyle.SHORT))
    }
}
