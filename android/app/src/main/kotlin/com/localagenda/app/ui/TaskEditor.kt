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
import androidx.compose.material3.Checkbox
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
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
import java.time.LocalDate
import java.time.LocalTime

/** Create or edit a task: title, optional due date (with or without a time), notes, done. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TaskEditorScreen(vm: AgendaViewModel, screen: Screen.EditTask, snackbar: SnackbarHostState) {
    var draft by remember(screen) { mutableStateOf(screen.draft) }
    val existing = draft.original?.file
    val leave = discardGuard(draft != screen.draft, vm::back)
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(stringResource(if (screen.draft.original == null) R.string.new_task else R.string.edit_task)) },
                navigationIcon = { IconButton(onClick = leave) { Icon(Icons.Filled.Close, stringResource(R.string.close)) } },
                actions = {
                    if (existing != null && screen.sourceCalendar != null && !screen.readOnly) {
                        IconButton(onClick = { vm.delete(screen.sourceCalendar, existing, draft.title) }) { Icon(Icons.Filled.Delete, stringResource(R.string.delete)) }
                    }
                    TextButton(onClick = { vm.saveTask(draft, screen.sourceCalendar) }, enabled = !screen.readOnly && (draft.title.isNotBlank())) { Text(stringResource(R.string.save)) }
                },
            )
        },
        snackbarHost = { SnackbarHost(snackbar) },
    ) { padding ->
        Column(Modifier.fillMaxSize().padding(padding).verticalScroll(rememberScrollState()).padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            OutlinedTextField(draft.title, { draft = draft.copy(title = it) }, label = { Text(stringResource(R.string.title)) }, textStyle = MaterialTheme.typography.titleLarge, singleLine = true, modifier = Modifier.fillMaxWidth())
            if (screen.readOnly) ReadOnlyBanner(vm, draft.calendar) else EditorRow(AppIcons.Event) { CalendarChips(vm, draft.calendar) { draft = draft.copy(calendar = it) } }
            EditorRow(AppIcons.Schedule) { Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Checkbox(draft.done, { draft = draft.copy(done = it) })
                Text(stringResource(R.string.task_done))
            }
            val due = draft.due
            if (due == null) {
                OutlinedButton(onClick = { draft = draft.copy(due = LocalDate.now()) }) { Text(stringResource(R.string.add_due_date)) }
            } else {
                DateTimeRow(
                    stringResource(R.string.due), due, draft.dueTime,
                    onDate = { draft = draft.copy(due = it) }, onTime = { draft = draft.copy(dueTime = it) },
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (draft.dueTime == null) OutlinedButton(onClick = { draft = draft.copy(dueTime = LocalTime.of(9, 0), tzid = draft.tzid) }) { Text(stringResource(R.string.add_time)) }
                    else OutlinedButton(onClick = { draft = draft.copy(dueTime = null) }) { Text(stringResource(R.string.remove_time)) }
                    TextButton(onClick = { draft = draft.copy(due = null, dueTime = null) }) { Text(stringResource(R.string.remove_due_date)) }
                }
            }
            } }
            EditorRow(AppIcons.Notes) { OutlinedTextField(draft.notes.orEmpty(), { draft = draft.copy(notes = it) }, label = { Text(stringResource(R.string.notes)) }, minLines = 3, modifier = Modifier.fillMaxWidth()) }
            draft.original?.origin?.takeIf { it.isNotBlank() }?.let { Badge(stringResource(R.string.created_by, it)) }
        }
    }
}
