package com.localagenda.app.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.localagenda.app.AgendaViewModel
import com.localagenda.app.CalendarEntry
import com.localagenda.app.R
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle

/** A Unix time as a short local date and time. */
fun shortMoment(secs: Long, zone: ZoneId): String =
    DateTimeFormatter.ofLocalizedDateTime(FormatStyle.SHORT).withLocale(java.util.Locale.getDefault()).format(Instant.ofEpochSecond(secs).atZone(zone))

/** Why a calendar takes no changes, in words; `null` when it takes them. */
@Composable
fun readOnlyReason(c: CalendarEntry, zone: ZoneId): String? {
    val url = c.subscriptionUrl ?: return if (c.readOnly) stringResource(R.string.read_only_reason) else null
    val lines = ArrayList<String>()
    lines += stringResource(R.string.subscribed_from, url)
    lines += c.lastUpdated?.let { stringResource(R.string.last_updated, shortMoment(it, zone)) } ?: stringResource(R.string.not_updated_yet)
    c.lastError?.let { lines += stringResource(R.string.last_refresh_failed, it) }
    return lines.joinToString("\n")
}

/** The lock and the reason, at the top of an editor whose calendar takes no changes. */
@Composable
fun ReadOnlyBanner(vm: AgendaViewModel, calendar: String) {
    val state by vm.state.collectAsState()
    val entry = state.calendars.firstOrNull { it.key == calendar } ?: return
    val why = readOnlyReason(entry, vm.zoneId) ?: stringResource(R.string.read_only_reason)
    Surface(color = MaterialTheme.colorScheme.secondaryContainer, shape = MaterialTheme.shapes.medium, modifier = Modifier.fillMaxWidth()) {
        Row(Modifier.padding(12.dp), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(Icons.Filled.Lock, stringResource(R.string.read_only), Modifier.size(20.dp))
            Text("${entry.name}\n$why", style = MaterialTheme.typography.bodyMedium)
        }
    }
}
