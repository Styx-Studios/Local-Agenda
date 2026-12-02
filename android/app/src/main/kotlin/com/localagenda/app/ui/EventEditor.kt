package com.localagenda.app.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Share
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.localagenda.app.AgendaViewModel
import com.localagenda.app.R
import com.localagenda.app.Screen
import com.localagenda.app.logic.DraftProblem
import com.localagenda.app.logic.EventDraft
import com.localagenda.app.logic.withReminder
import com.localagenda.app.logic.withoutReminder

/** The calendars an item can go into (the ones that can be written now), as dropdown options. */
@Composable
fun CalendarField(vm: AgendaViewModel, selected: String, onSelect: (String) -> Unit) {
    val state by vm.state.collectAsState()
    val options = state.calendars.filter { it.available }.map { it.key to it.name }
    DropdownField(stringResource(R.string.calendar), options.firstOrNull { it.first == selected }?.second.orEmpty(), options, onSelect)
}

/** Create or edit an event, full screen. An edit changes the whole series (see the note on recurring ones). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun EventEditorScreen(vm: AgendaViewModel, screen: Screen.EditEvent, snackbar: SnackbarHostState, onShare: (calendar: String, file: String) -> Unit) {
    var draft by remember(screen) { mutableStateOf(screen.draft) }
    val existing = draft.original?.file
    val problem = draft.problem()
    val canSave = draft.title.isNotBlank() && problem == null

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(stringResource(if (screen.draft.original == null) R.string.new_event else R.string.edit_event)) },
                navigationIcon = { IconButton(onClick = vm::back) { Icon(Icons.Filled.Close, stringResource(R.string.close)) } },
                actions = {
                    if (existing != null && screen.sourceCalendar != null) {
                        IconButton(onClick = { onShare(screen.sourceCalendar, existing) }) { Icon(Icons.Filled.Share, stringResource(R.string.share)) }
                        IconButton(onClick = { vm.delete(screen.sourceCalendar, existing, draft.title) }) { Icon(Icons.Filled.Delete, stringResource(R.string.delete)) }
                    }
                    TextButton(onClick = { vm.saveEvent(draft, screen.sourceCalendar) }, enabled = canSave) { Text(stringResource(R.string.save)) }
                },
            )
        },
        snackbarHost = { SnackbarHost(snackbar) },
    ) { padding ->
        Column(Modifier.fillMaxSize().padding(padding).verticalScroll(rememberScrollState()).padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            OutlinedTextField(draft.title, { draft = draft.copy(title = it) }, label = { Text(stringResource(R.string.title)) }, singleLine = true, modifier = Modifier.fillMaxWidth())
            CalendarField(vm, draft.calendar) { draft = draft.copy(calendar = it) }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(stringResource(R.string.all_day), Modifier.weight(1f))
                Switch(draft.allDay, { draft = draft.copy(allDay = it) })
            }
            DateTimeRow(
                stringResource(R.string.starts), draft.startDate, if (draft.allDay) null else draft.startTime,
                onDate = { draft = draft.withStart(it, draft.startTime) }, onTime = { draft = draft.withStart(draft.startDate, it) },
            )
            DateTimeRow(
                stringResource(R.string.ends), draft.endDate, if (draft.allDay) null else draft.endTime,
                onDate = { draft = draft.copy(endDate = it) }, onTime = { draft = draft.copy(endTime = it) },
            )
            if (problem == DraftProblem.END_BEFORE_START) Text(stringResource(R.string.problem_end_before_start), color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
            OutlinedTextField(draft.location.orEmpty(), { draft = draft.copy(location = it) }, label = { Text(stringResource(R.string.location)) }, singleLine = true, modifier = Modifier.fillMaxWidth())
            OutlinedTextField(draft.notes.orEmpty(), { draft = draft.copy(notes = it) }, label = { Text(stringResource(R.string.notes)) }, minLines = 3, modifier = Modifier.fillMaxWidth())
            RemindersSection(draft.reminders, onAdd = { draft = draft.copy(reminders = withReminder(draft.reminders, it)) }, onRemove = { draft = draft.copy(reminders = withoutReminder(draft.reminders, it)) })
            RecurrenceSection(draft.rule) { draft = draft.copy(rule = it) }
            if (screen.recurringNote) Text(stringResource(R.string.series_note), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            draft.original?.origin?.takeIf { it.isNotBlank() }?.let { Text(stringResource(R.string.created_by, it), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.tertiary) }
        }
    }
}
