package com.localagenda.app.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.localagenda.app.AgendaViewModel
import com.localagenda.app.R

/** One editor section: a quiet leading icon and the content beside it. [icon] null keeps the alignment. */
@Composable
fun EditorRow(icon: ImageVector?, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    Row(modifier, verticalAlignment = Alignment.Top) {
        if (icon != null) Icon(icon, null, Modifier.padding(top = 14.dp).size(24.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant) else Spacer(Modifier.size(24.dp))
        Spacer(Modifier.width(16.dp))
        androidx.compose.foundation.layout.Box(Modifier.weight(1f)) { content() }
    }
}

/** The calendars an item can go into, as chips with the calendar's color (the ones that can be written now). */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun CalendarChips(vm: AgendaViewModel, selected: String, onSelect: (String) -> Unit) {
    val state by vm.state.collectAsState()
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        // Only calendars that take changes; a read-only one shows in the editor's banner instead.
        for (c in state.calendars.filter { it.writable }) {
            FilterChip(
                selected = c.key == selected, onClick = { onSelect(c.key) },
                label = { Text(c.name, maxLines = 1) },
                leadingIcon = { ColorDot(parseColor(c.shownColor), 12.dp) },
            )
        }
    }
}

/**
 * Asks before leaving an editor with unsaved changes. Returns a function that requests leaving:
 * it runs [leave] right away when [dirty] is false, otherwise shows the confirmation first.
 */
@Composable
fun discardGuard(dirty: Boolean, leave: () -> Unit): () -> Unit {
    var asking by androidx.compose.runtime.remember { androidx.compose.runtime.mutableStateOf(false) }
    BackHandler(enabled = dirty) { asking = true }
    if (asking) {
        AlertDialog(
            onDismissRequest = { asking = false },
            title = { Text(stringResource(R.string.discard_title)) },
            text = { Text(stringResource(R.string.discard_text)) },
            confirmButton = { TextButton(onClick = { asking = false; leave() }) { Text(stringResource(R.string.discard)) } },
            dismissButton = { TextButton(onClick = { asking = false }) { Text(stringResource(R.string.keep_editing)) } },
        )
    }
    return { if (dirty) asking = true else leave() }
}
