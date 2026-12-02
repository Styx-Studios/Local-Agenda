package com.localagenda.app.ui

import android.os.Build
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.localagenda.app.AgendaViewModel
import com.localagenda.app.R
import com.localagenda.app.alarm.Health
import com.localagenda.app.alarm.HealthState
import java.time.Instant
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle

/** One row per thing the reminders need: its state and the way to fix it, then the tests and the late list. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun HealthScreen(vm: AgendaViewModel, pickers: Pickers, snackbar: SnackbarHostState) {
    val health by vm.health.collectAsState()
    val state by vm.state.collectAsState()
    val context = LocalContext.current
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(stringResource(R.string.health_title)) },
                navigationIcon = { IconButton(onClick = vm::back) { Icon(Icons.AutoMirrored.Filled.ArrowBack, stringResource(R.string.back)) } },
            )
        },
        snackbarHost = { SnackbarHost(snackbar) },
    ) { padding ->
        Column(Modifier.fillMaxSize().padding(padding).verticalScroll(rememberScrollState())) {
            if (health.problems.isEmpty()) {
                Row(Modifier.padding(16.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Icon(Icons.Filled.CheckCircle, null, tint = MaterialTheme.colorScheme.primary)
                    Text(stringResource(R.string.health_all_good))
                }
            }

            Requirement(R.string.health_exact, R.string.health_exact_desc, health.exactAlarms) { Health.open(context, Health.Target.EXACT) }
            Requirement(R.string.health_notifications, R.string.health_notifications_desc, health.notifications) {
                if (Build.VERSION.SDK_INT >= 33) pickers.askNotifications() else Health.open(context, Health.Target.NOTIFICATIONS)
            }
            Requirement(R.string.health_battery, R.string.health_battery_desc, health.batteryUnrestricted) { Health.open(context, Health.Target.BATTERY) }
            if (Build.VERSION.SDK_INT >= 34) {
                Requirement(R.string.health_fullscreen, R.string.health_fullscreen_desc, health.fullScreen) { Health.open(context, Health.Target.FULL_SCREEN) }
            }
            Requirement(R.string.health_dnd, R.string.health_dnd_desc, health.dndAccess) { Health.open(context, Health.Target.DND) }

            if (health.xiaomi) {
                Section(stringResource(R.string.health_xiaomi_title))
                Text(stringResource(R.string.health_xiaomi_hint), Modifier.padding(horizontal = 16.dp), style = MaterialTheme.typography.bodyMedium)
                Row(Modifier.padding(horizontal = 16.dp, vertical = 8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedButton(onClick = { Health.open(context, Health.Target.XIAOMI_AUTOSTART) }) { Text(stringResource(R.string.health_xiaomi_autostart)) }
                    OutlinedButton(onClick = { Health.open(context, Health.Target.XIAOMI_BATTERY) }) { Text(stringResource(R.string.health_xiaomi_battery)) }
                }
            }

            Section(stringResource(R.string.health_ring_title))
            Text(stringResource(R.string.health_ring_desc), Modifier.padding(horizontal = 16.dp), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            for (c in state.calendars.filter { it.available }) {
                Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                    ColorDot(parseColor(c.shownColor), 12.dp)
                    Text(c.name, Modifier.weight(1f).padding(start = 12.dp), maxLines = 1)
                    Switch(checked = c.key in health.ringCalendars, onCheckedChange = { vm.setRing(c.key, it) })
                }
            }

            Section(stringResource(R.string.health_tests))
            Row(Modifier.padding(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(onClick = { vm.scheduleTest(ring = true) }) { Text(stringResource(R.string.health_test_alarm)) }
            }
            OutlinedButton(onClick = { vm.scheduleTest(ring = false) }, modifier = Modifier.padding(horizontal = 16.dp)) {
                Text(stringResource(R.string.health_test_reminder))
            }

            Section(stringResource(R.string.health_late_title))
            if (health.late.isEmpty()) {
                Text(stringResource(R.string.health_late_none), Modifier.padding(horizontal = 16.dp), color = MaterialTheme.colorScheme.onSurfaceVariant)
            } else {
                val fmt = DateTimeFormatter.ofLocalizedDateTime(FormatStyle.SHORT)
                val zone = vm.zoneId
                for (l in health.late) {
                    Text(
                        stringResource(R.string.health_late_item, l.title.ifBlank { "—" }, fmt.format(Instant.ofEpochMilli(l.scheduledAt).atZone(zone)), fmt.format(Instant.ofEpochMilli(l.firedAt).atZone(zone))),
                        Modifier.padding(horizontal = 16.dp, vertical = 2.dp), style = MaterialTheme.typography.bodySmall,
                    )
                }
                TextButton(onClick = vm::clearLate, modifier = Modifier.padding(horizontal = 8.dp)) { Text(stringResource(R.string.health_late_clear)) }
            }
            Spacer(Modifier.height(24.dp))
        }
    }
}

@Composable
private fun Section(text: String) {
    HorizontalDivider(Modifier.padding(top = 8.dp))
    Text(text, style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.primary, modifier = Modifier.padding(start = 16.dp, top = 16.dp, bottom = 4.dp))
}

@Composable
private fun Requirement(title: Int, desc: Int, ok: Boolean, onFix: () -> Unit) {
    Row(Modifier.fillMaxWidth().clickable(enabled = !ok, onClick = onFix).padding(horizontal = 16.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
        Icon(
            if (ok) Icons.Filled.CheckCircle else Icons.Filled.Warning, null,
            tint = if (ok) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.error,
        )
        Column(Modifier.weight(1f).padding(horizontal = 16.dp)) {
            Text(stringResource(title), style = MaterialTheme.typography.bodyLarge)
            Text(
                stringResource(if (ok) R.string.health_on else R.string.health_off) + (if (ok) "" else " · " + stringResource(desc)),
                style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        if (!ok) TextButton(onClick = onFix) { Text(stringResource(R.string.health_fix)) }
    }
}

/** The one-line banner on the main screen when something stops reminders. */
@Composable
fun HealthBanner(problems: List<HealthState.Problem>, onOpen: () -> Unit) {
    if (problems.isEmpty()) return
    val exact = stringResource(R.string.health_problem_exact)
    val notifications = stringResource(R.string.health_problem_notifications)
    val text = problems.joinToString(", ") { if (it == HealthState.Problem.EXACT) exact else notifications }
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(Icons.Filled.Warning, null, tint = MaterialTheme.colorScheme.error)
        Text(stringResource(R.string.health_banner, text), Modifier.weight(1f).padding(horizontal = 12.dp), style = MaterialTheme.typography.bodySmall)
        TextButton(onClick = onOpen) { Text(stringResource(R.string.health_banner_fix)) }
    }
}
