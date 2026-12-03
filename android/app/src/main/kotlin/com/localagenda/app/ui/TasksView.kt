package com.localagenda.app.ui

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material3.Checkbox
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SwipeToDismissBox
import androidx.compose.material3.SwipeToDismissBoxValue
import androidx.compose.material3.Text
import androidx.compose.material3.rememberSwipeToDismissBoxState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import com.localagenda.app.AgendaViewModel
import com.localagenda.app.MainState
import com.localagenda.app.R
import com.localagenda.app.TaskItem
import com.localagenda.app.data.CalendarStore
import com.localagenda.app.logic.TaskBucket
import com.localagenda.app.logic.groupTasks
import com.localagenda.app.logic.parseWire
import java.time.LocalDate

private fun TaskItem.dueDate(): LocalDate? = rec.due?.let(::parseWire)?.date

/** Tasks in sections (overdue, today, upcoming, no date, done); the done section starts collapsed. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun TasksView(vm: AgendaViewModel, s: MainState) {
    var doneOpen by rememberSaveable { mutableStateOf(false) }
    val today = LocalDate.now(vm.zoneId)
    val groups = remember(s.tasks, today) { groupTasks(s.tasks, today, { it.dueDate() }, { it.rec.done }) }
    if (groups.isEmpty()) {
        EmptyState(Icons.Filled.Check, stringResource(R.string.empty_tasks_title), stringResource(R.string.empty_tasks))
        return
    }
    LazyColumn(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(2.dp)) {
        for (g in groups) {
            val done = g.bucket == TaskBucket.DONE
            item(key = "h${g.bucket}") {
                SectionHeader(g.bucket, g.items.size, if (done) doneOpen else null, Modifier.animateItem()) { doneOpen = !doneOpen }
            }
            if (!done || doneOpen) items(g.items, key = { "${it.calendar}|${it.rec.uid}" }) { t -> TaskRow(vm, s, t, today, Modifier.animateItem()) }
        }
        item { Spacer(Modifier.height(88.dp)) }
    }
}

@Composable
private fun SectionHeader(bucket: TaskBucket, count: Int, expanded: Boolean?, modifier: Modifier, onToggle: () -> Unit) {
    val label = stringResource(
        when (bucket) {
            TaskBucket.OVERDUE -> R.string.tasks_overdue
            TaskBucket.TODAY -> R.string.today
            TaskBucket.UPCOMING -> R.string.tasks_upcoming
            TaskBucket.NO_DATE -> R.string.tasks_no_date
            TaskBucket.DONE -> R.string.task_done
        },
    )
    val color = if (bucket == TaskBucket.OVERDUE) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant
    val click = if (expanded != null) Modifier.clickable(onClick = onToggle) else Modifier
    Row(modifier.fillMaxWidth().then(click).padding(start = 16.dp, end = 16.dp, top = 14.dp, bottom = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        Text("$label  ·  $count", style = MaterialTheme.typography.titleSmall, color = color, modifier = Modifier.weight(1f))
        if (expanded != null) Icon(if (expanded) AppIcons.ExpandLess else AppIcons.ExpandMore, null, tint = color)
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun TaskRow(vm: AgendaViewModel, s: MainState, t: TaskItem, today: LocalDate, modifier: Modifier) {
    // A fresh swipe state whenever the task changes section, so a completed row does not keep its swiped offset.
    key(t.rec.done) {
        val state = rememberSwipeToDismissBoxState(confirmValueChange = {
            if (it == SwipeToDismissBoxValue.StartToEnd) { vm.setTaskDone(t, !t.rec.done); true } else false
        })
        val locked = s.isReadOnly(t.calendar)
        SwipeToDismissBox(
            state, modifier = modifier, enableDismissFromStartToEnd = !locked, enableDismissFromEndToStart = false,
            backgroundContent = {
                Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.primaryContainer).padding(start = 20.dp), contentAlignment = Alignment.CenterStart) {
                    Icon(Icons.Filled.Check, null, tint = MaterialTheme.colorScheme.onPrimaryContainer)
                }
            },
        ) { TaskContent(vm, s, t, today) }
    }
}

@Composable
private fun TaskContent(vm: AgendaViewModel, s: MainState, t: TaskItem, today: LocalDate) {
    val due = t.dueDate()
    val title = t.rec.title.ifBlank { stringResource(R.string.no_title) }
    Row(Modifier.fillMaxWidth().background(MaterialTheme.colorScheme.background).clickable { vm.openTask(t) }.padding(horizontal = 8.dp, vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        Checkbox(t.rec.done, { vm.setTaskDone(t, it) }, enabled = !s.isReadOnly(t.calendar))
        Column(Modifier.weight(1f).padding(vertical = 4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(
                title, style = MaterialTheme.typography.bodyLarge,
                textDecoration = if (t.rec.done) TextDecoration.LineThrough else null,
                color = if (t.rec.done) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.onSurface,
            )
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                if (due != null) DueChip(due, today, t.rec.done)
                if (s.selected == CalendarStore.ALL) CalendarChip(s.nameOf(t.calendar), parseColor(s.colorOf(t.calendar)))
                t.rec.origin?.takeIf { it.isNotBlank() }?.let { Badge(stringResource(R.string.created_by, it)) }
            }
        }
        Spacer(Modifier.width(8.dp))
    }
}

/** The due date as a small chip: red when overdue, indigo when due today, quiet otherwise. */
@Composable
private fun DueChip(due: LocalDate, today: LocalDate, done: Boolean) {
    val scheme = MaterialTheme.colorScheme
    val (bg, fg) = when {
        done -> scheme.surfaceContainerHigh to scheme.onSurfaceVariant
        due < today -> scheme.errorContainer to scheme.onErrorContainer
        due == today -> scheme.primaryContainer to scheme.onPrimaryContainer
        else -> scheme.surfaceContainerHigh to scheme.onSurfaceVariant
    }
    val text = if (due == today) stringResource(R.string.today) else formatDueDate(due, currentLocale())
    Text(text, style = MaterialTheme.typography.labelSmall, color = fg, modifier = Modifier.clip(RoundedCornerShape(50)).background(bg).padding(horizontal = 8.dp, vertical = 2.dp))
}
