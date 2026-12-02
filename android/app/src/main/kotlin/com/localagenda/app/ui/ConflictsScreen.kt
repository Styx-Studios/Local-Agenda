package com.localagenda.app.ui

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.localagenda.app.AgendaViewModel
import com.localagenda.app.R
import com.localagenda.app.Screen
import com.localagenda.app.ffi.ConflictKindRec
import com.localagenda.app.ffi.ConflictRec
import com.localagenda.app.ffi.ItemRec
import com.localagenda.app.ffi.VersionRec
import com.localagenda.app.logic.parseWire
import java.util.Locale

/** Conflicting copies of an item (Syncthing, OneDrive, same UID): the versions side by side, keep one. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ConflictsScreen(vm: AgendaViewModel, screen: Screen.Conflicts, snackbar: SnackbarHostState) {
    val conflicts by vm.conflicts.collectAsState()
    val state by vm.state.collectAsState()
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(stringResource(R.string.conflicts_of, state.nameOf(screen.calendar))) },
                navigationIcon = { IconButton(onClick = vm::back) { Icon(Icons.AutoMirrored.Filled.ArrowBack, stringResource(R.string.back)) } },
            )
        },
        snackbarHost = { SnackbarHost(snackbar) },
    ) { padding ->
        Box(Modifier.fillMaxSize().padding(padding)) {
            if (conflicts.conflicts.isEmpty()) {
                Text(stringResource(R.string.conflicts_none), Modifier.align(Alignment.Center), color = MaterialTheme.colorScheme.onSurfaceVariant)
            } else {
                LazyColumn(Modifier.fillMaxSize(), contentPadding = androidx.compose.foundation.layout.PaddingValues(16.dp), verticalArrangement = Arrangement.spacedBy(20.dp)) {
                    items(conflicts.conflicts, key = { it.uid }) { c -> ConflictBlock(c) { keep -> vm.resolve(screen.calendar, c.uid, keep) } }
                }
            }
        }
    }
}

@Composable
private fun ConflictBlock(c: ConflictRec, onKeep: (String) -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(stringResource(conflictKindLabel(c.kind)), style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.error)
        val two = c.versions.size <= 2
        Row(
            if (two) Modifier.fillMaxWidth() else Modifier.horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            for (v in c.versions) VersionCard(v, v.file == c.suggested, if (two) Modifier.weight(1f) else Modifier.width(220.dp)) { onKeep(v.file) }
        }
    }
}

@Composable
private fun VersionCard(v: VersionRec, suggested: Boolean, modifier: Modifier, onKeep: () -> Unit) {
    val (title, time, modified) = describeVersion(v.item)
    Card(modifier) {
        Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(title.ifBlank { stringResource(R.string.no_title) }, style = MaterialTheme.typography.titleSmall, maxLines = 3)
            if (time.isNotBlank()) Text(time, style = MaterialTheme.typography.bodySmall)
            Text(stringResource(R.string.modified_at, modified.ifBlank { "—" }), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Text(stringResource(R.string.source_file, v.file), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 2)
            if (suggested) Text(stringResource(R.string.suggested), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.primary)
            Button(onClick = onKeep, modifier = Modifier.fillMaxWidth()) { Text(stringResource(R.string.keep_this), maxLines = 1) }
        }
    }
}

private fun conflictKindLabel(k: ConflictKindRec): Int = when (k) {
    ConflictKindRec.SYNCTHING -> R.string.conflict_syncthing
    ConflictKindRec.ONE_DRIVE -> R.string.conflict_onedrive
    ConflictKindRec.GENERIC -> R.string.conflict_generic
    ConflictKindRec.SAME_UID -> R.string.conflict_same_uid
}

/** Title, when, last modified: the wire strings shown plainly (they are what is in the file). */
private fun describeVersion(item: ItemRec): Triple<String, String, String> = when (item) {
    is ItemRec.Event -> Triple(item.event.title, plain(item.event.start) + (item.event.end?.let { " → " + plain(it) } ?: ""), plain(item.event.lastModified))
    is ItemRec.Task -> Triple(item.task.title, item.task.due?.let { plain(it) }.orEmpty(), plain(item.task.lastModified))
}

private fun plain(wire: String?): String {
    val w = wire?.let(::parseWire) ?: return wire.orEmpty()
    val time = w.time?.let { " " + java.time.format.DateTimeFormatter.ofPattern("HH:mm", Locale.ROOT).format(it) }.orEmpty()
    return w.date.toString() + time + if (w.tz == com.localagenda.app.logic.Tz.Utc) " UTC" else ""
}
