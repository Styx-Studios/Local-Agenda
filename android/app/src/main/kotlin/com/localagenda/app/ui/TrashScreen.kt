package com.localagenda.app.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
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
import com.localagenda.app.ffi.ItemRec

/** What is in a calendar's trash: restore one item, or empty it for good (after a confirmation). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TrashScreen(vm: AgendaViewModel, screen: Screen.Trash, snackbar: SnackbarHostState) {
    val trash by vm.trash.collectAsState()
    val state by vm.state.collectAsState()
    var confirm by remember { mutableStateOf(false) }
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(stringResource(R.string.trash_of, state.nameOf(screen.calendar))) },
                navigationIcon = { IconButton(onClick = vm::back) { Icon(Icons.AutoMirrored.Filled.ArrowBack, stringResource(R.string.back)) } },
                actions = { if (trash.items.isNotEmpty()) IconButton(onClick = { confirm = true }) { Icon(Icons.Filled.Delete, stringResource(R.string.empty_trash)) } },
            )
        },
        snackbarHost = { SnackbarHost(snackbar) },
    ) { padding ->
        Box(Modifier.fillMaxSize().padding(padding)) {
            when {
                trash.loading -> CircularProgressIndicator(Modifier.align(Alignment.Center))
                trash.items.isEmpty() -> Text(stringResource(R.string.trash_empty), Modifier.align(Alignment.Center), color = MaterialTheme.colorScheme.onSurfaceVariant)
                else -> LazyColumn(Modifier.fillMaxSize()) {
                    items(trash.items, key = { it.file }) { t ->
                        Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            Column(Modifier.weight(1f)) {
                                Text(titleOf(t.item).ifBlank { t.file }, style = MaterialTheme.typography.bodyLarge, maxLines = 2)
                                Text(t.file, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1)
                            }
                            TextButton(onClick = { vm.restore(screen.calendar, t.file) }) { Text(stringResource(R.string.restore)) }
                        }
                        HorizontalDivider()
                    }
                }
            }
        }
    }
    if (confirm) {
        ConfirmDialog(
            title = stringResource(R.string.empty_trash),
            text = stringResource(R.string.empty_trash_text),
            confirm = stringResource(R.string.empty_trash_confirm),
            onConfirm = { confirm = false; vm.emptyTrash(screen.calendar) },
            onDismiss = { confirm = false },
        )
    }
}

private fun titleOf(item: ItemRec?): String = when (item) {
    is ItemRec.Event -> item.event.title
    is ItemRec.Task -> item.task.title
    null -> ""
}
