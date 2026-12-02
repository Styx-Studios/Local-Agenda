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
import androidx.compose.material3.Checkbox
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import com.localagenda.app.AgendaViewModel
import com.localagenda.app.MainState
import com.localagenda.app.R
import com.localagenda.app.TaskItem
import com.localagenda.app.data.CalendarStore
import com.localagenda.app.logic.parseWire
import java.time.LocalDate

/** The tasks of the selected calendar(s): open ones first by due date, a checkbox to complete. */
@Composable
fun TasksView(vm: AgendaViewModel, s: MainState) {
    var showDone by rememberSaveable { mutableStateOf(true) }
    val tasks = if (showDone) s.tasks else s.tasks.filter { !it.rec.done }
    Column(Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(stringResource(R.string.show_completed), Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
            Switch(showDone, { showDone = it })
        }
        if (tasks.isEmpty()) {
            Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { Text(stringResource(R.string.empty_tasks), color = MaterialTheme.colorScheme.onSurfaceVariant) }
        } else {
            LazyColumn(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                items(tasks, key = { "${it.calendar}|${it.rec.uid}" }) { t -> TaskRow(vm, s, t) }
            }
        }
    }
}

@Composable
private fun TaskRow(vm: AgendaViewModel, s: MainState, t: TaskItem) {
    val locale = currentLocale()
    val due = t.rec.due?.let(::parseWire)?.date
    val overdue = due != null && !t.rec.done && due < LocalDate.now(vm.zoneId)
    Row(Modifier.fillMaxWidth().clickable { vm.openTask(t) }.padding(horizontal = 8.dp, vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        Checkbox(t.rec.done, { vm.setTaskDone(t, it) })
        Column(Modifier.weight(1f)) {
            Text(
                t.rec.title.ifBlank { stringResource(R.string.no_title) },
                style = MaterialTheme.typography.bodyLarge,
                textDecoration = if (t.rec.done) TextDecoration.LineThrough else null,
                color = if (t.rec.done) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.onSurface,
            )
            if (due != null) {
                Text(
                    stringResource(R.string.due_on, formatDateShort(due, locale)),
                    style = MaterialTheme.typography.bodySmall,
                    color = if (overdue) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            t.rec.origin?.takeIf { it.isNotBlank() }?.let { Text(stringResource(R.string.created_by, it), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.tertiary) }
        }
        if (s.selected == CalendarStore.ALL) {
            ColorDot(parseColor(s.colorOf(t.calendar)), 10.dp)
            Spacer(Modifier.width(8.dp))
        }
    }
}
