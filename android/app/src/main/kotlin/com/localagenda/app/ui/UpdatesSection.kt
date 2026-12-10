package com.localagenda.app.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Button
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.localagenda.app.AgendaViewModel
import com.localagenda.app.R
import com.localagenda.app.update.UpdateFailure
import com.localagenda.app.update.UpdateState

/** Settings: the switch for the in-app updater (off by default), "check now" and what the last check found. */
@Composable
fun UpdatesSection(vm: AgendaViewModel) {
    val updater = vm.updater
    val enabled by updater.enabled.collectAsState()
    val state by updater.state.collectAsState()
    Text(stringResource(R.string.updates_title), style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.primary, modifier = Modifier.padding(start = 16.dp, top = 20.dp, bottom = 4.dp))
    ListItem(
        modifier = Modifier.clickable { updater.setEnabled(!enabled) },
        headlineContent = { Text(stringResource(R.string.updates_switch)) },
        supportingContent = { Text(stringResource(R.string.updates_switch_hint)) },
        trailingContent = { Switch(enabled, { updater.setEnabled(it) }) },
    )
    if (!enabled) return
    ListItem(
        headlineContent = { Text(statusText(state)) },
        supportingContent = {
            val s = state
            if (s is UpdateState.Downloading && s.total > 0) {
                LinearProgressIndicator(progress = { (s.done.toFloat() / s.total).coerceIn(0f, 1f) }, modifier = Modifier.fillMaxWidth().padding(top = 6.dp))
            }
        },
    )
    Row(Modifier.padding(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        val busy = state is UpdateState.Checking || state is UpdateState.Downloading || state is UpdateState.Installing
        val s = state
        if (s is UpdateState.Available) Button(onClick = { updater.install(s.offer) }) { Text(stringResource(R.string.updates_install)) }
        if (s is UpdateState.NeedsPermission) Button(onClick = { updater.install(s.offer) }) { Text(stringResource(R.string.updates_install)) }
        OutlinedButton(onClick = updater::check, enabled = !busy) { Text(stringResource(R.string.updates_check_now)) }
    }
}

@Composable
private fun statusText(s: UpdateState): String = when (s) {
    UpdateState.Idle -> stringResource(R.string.updates_idle)
    UpdateState.Checking -> stringResource(R.string.updates_checking)
    UpdateState.UpToDate -> stringResource(R.string.updates_up_to_date)
    is UpdateState.Available -> stringResource(R.string.updates_available, s.offer.version)
    is UpdateState.Downloading -> stringResource(R.string.updates_downloading)
    UpdateState.Installing -> stringResource(R.string.updates_installing)
    is UpdateState.NeedsPermission -> stringResource(R.string.updates_needs_permission)
    is UpdateState.Refused -> stringResource(R.string.update_failed_notice, s.text)
    is UpdateState.Failed -> stringResource(
        when (s.reason) {
            UpdateFailure.NETWORK -> R.string.update_error_network
            UpdateFailure.HTTP -> R.string.update_error_http
            UpdateFailure.TOO_LARGE -> R.string.update_error_too_large
            UpdateFailure.DIGEST, UpdateFailure.NO_CHECKSUM -> R.string.update_error_digest
            UpdateFailure.STORAGE -> R.string.update_error_storage
            UpdateFailure.INSTALL -> R.string.update_error_install
        },
    )
}
