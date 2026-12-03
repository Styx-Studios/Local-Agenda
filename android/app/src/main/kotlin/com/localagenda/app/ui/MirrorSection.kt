package com.localagenda.app.ui

import android.Manifest
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Checkbox
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.foundation.selection.toggleable
import androidx.compose.ui.unit.dp
import com.localagenda.app.AgendaViewModel
import com.localagenda.app.R
import com.localagenda.app.mirror.SystemMirror

/**
 * Settings: the read-only copy in the system calendar. The calendar permission is asked only when
 * the switch is turned on; a refusal leaves the switch off with a line that says why.
 */
@Composable
fun MirrorSection(vm: AgendaViewModel) {
    val context = LocalContext.current
    val mirror by vm.mirrorUi.collectAsState()
    val state by vm.state.collectAsState()
    var denied by rememberSaveable { mutableStateOf(false) }
    // Read on every composition (a cheap check): the user may have taken the permission away in the system settings.
    val granted = SystemMirror.hasPermission(context)
    val on = mirror.on && granted
    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { result ->
        val ok = result.values.isNotEmpty() && result.values.all { it }
        denied = !ok
        vm.setMirror(ok)
    }
    SectionTitle(stringResource(R.string.mirror_section))
    ListItem(
        modifier = Modifier.toggleable(value = on, role = Role.Switch) { want ->
            when {
                !want -> vm.setMirror(false)
                SystemMirror.hasPermission(context) -> { denied = false; vm.setMirror(true) }
                else -> ask.launch(arrayOf(Manifest.permission.READ_CALENDAR, Manifest.permission.WRITE_CALENDAR))
            }
        },
        headlineContent = { Text(stringResource(R.string.mirror_switch)) },
        supportingContent = { Text(stringResource(R.string.mirror_hint)) },
        trailingContent = { Switch(checked = on, onCheckedChange = null) },
    )
    val warning = when {
        denied -> R.string.mirror_denied
        mirror.on && !granted -> R.string.mirror_permission_lost
        else -> null
    }
    if (warning != null) {
        Text(stringResource(warning), color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.padding(horizontal = 16.dp))
        TextButton(
            onClick = {
                context.startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", context.packageName, null)))
            },
            modifier = Modifier.padding(start = 4.dp),
        ) { Text(stringResource(R.string.mirror_open_app_settings)) }
    }
    if (on && state.calendars.size > 1) {
        Text(stringResource(R.string.mirror_which), style = MaterialTheme.typography.bodyMedium, modifier = Modifier.padding(start = 16.dp, top = 8.dp))
        for (c in state.calendars) {
            val included = c.key !in mirror.skipped
            ListItem(
                modifier = Modifier.toggleable(value = included, role = Role.Checkbox) { vm.setMirrored(c.key, it) },
                leadingContent = { ColorDot(parseColor(c.shownColor), 14.dp) },
                headlineContent = { Text(c.name) },
                trailingContent = { Checkbox(checked = included, onCheckedChange = null) },
            )
        }
    }
}
