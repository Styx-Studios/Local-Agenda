package com.localagenda.app.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.annotation.StringRes
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.DateRange
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Notifications
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationDrawerItem
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.localagenda.app.CalendarEntry
import com.localagenda.app.R
import com.localagenda.app.data.CalendarStore

/** What the side panel can ask for. */
class DrawerActions(
    val onSelect: (String) -> Unit,
    val onAdd: () -> Unit,
    val onSettings: () -> Unit,
    val onEdit: (CalendarEntry) -> Unit,
    val onRemove: (CalendarEntry) -> Unit,
    val onRepick: (CalendarEntry) -> Unit,
    val onTrash: (CalendarEntry) -> Unit,
    val onConflicts: (CalendarEntry) -> Unit,
    val onHealth: () -> Unit,
)

/** The calendars, one at a time; "All calendars" is an option, never the default. Then the tools and the settings. */
@Composable
fun CalendarDrawerContent(calendars: List<CalendarEntry>, selected: String, actions: DrawerActions, modifier: Modifier = Modifier) {
    val current = calendars.firstOrNull { it.key == selected && it.available }
    val withConflicts = current?.takeIf { it.conflicts > 0 } ?: calendars.firstOrNull { it.available && it.conflicts > 0 }
    Column(modifier.verticalScroll(rememberScrollState()).padding(vertical = 12.dp)) {
        DrawerHeader()
        DrawerSection(stringResource(R.string.calendars))
        for (c in calendars) CalendarRow(c, c.key == selected, actions)
        if (calendars.size > 1) {
            NavigationDrawerItem(
                icon = { Icon(Icons.Filled.DateRange, null) },
                label = { Text(stringResource(R.string.all_calendars)) },
                badge = { CountBadge(calendars.sumOf { it.count }) },
                selected = selected == CalendarStore.ALL,
                onClick = { actions.onSelect(CalendarStore.ALL) },
                modifier = Modifier.padding(horizontal = 12.dp),
            )
        }
        NavigationDrawerItem(
            icon = { Icon(Icons.Filled.Add, null) }, label = { Text(stringResource(R.string.add_calendar)) },
            selected = false, onClick = actions.onAdd, modifier = Modifier.padding(horizontal = 12.dp),
        )
        HorizontalDivider(Modifier.padding(horizontal = 28.dp, vertical = 8.dp))
        if (current != null) DrawerLink(Icons.Filled.Delete, R.string.trash) { actions.onTrash(current) }
        if (withConflicts != null) DrawerLink(Icons.Filled.Warning, R.string.conflicts_title) { actions.onConflicts(withConflicts) }
        DrawerLink(Icons.Filled.Notifications, R.string.health_title, actions.onHealth)
        DrawerLink(Icons.Filled.Settings, R.string.settings, actions.onSettings)
    }
}

@Composable
private fun DrawerLink(icon: ImageVector, @StringRes label: Int, onClick: () -> Unit) {
    NavigationDrawerItem(
        icon = { Icon(icon, null) }, label = { Text(stringResource(label)) },
        selected = false, onClick = onClick, modifier = Modifier.padding(horizontal = 12.dp),
    )
}

@Composable
private fun CalendarRow(c: CalendarEntry, selected: Boolean, actions: DrawerActions) {
    var menu by remember { mutableStateOf(false) }
    val dim = if (c.available) Color.Unspecified else MaterialTheme.colorScheme.error
    Row(Modifier.padding(horizontal = 12.dp), verticalAlignment = Alignment.CenterVertically) {
        NavigationDrawerItem(
            icon = { Swatch(parseColor(c.shownColor)) },
            label = {
                Column {
                    Text(c.name.ifBlank { "—" }, color = dim, maxLines = 1)
                    val sub = calendarStatus(c)
                    if (sub != null) Text(sub, style = MaterialTheme.typography.bodySmall, color = if (c.available) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.error, maxLines = 2)
                }
            },
            badge = { if (c.conflicts > 0) Icon(Icons.Filled.Warning, stringResource(R.string.conflicts), tint = MaterialTheme.colorScheme.error) else CountBadge(c.count) },
            selected = selected,
            onClick = { if (c.needsPick) actions.onRepick(c) else actions.onSelect(c.key) },
            modifier = Modifier.weight(1f),
        )
        Box {
            IconButton(onClick = { menu = true }) { Icon(Icons.Filled.MoreVert, stringResource(R.string.more)) }
            DropdownMenu(expanded = menu, onDismissRequest = { menu = false }) {
                if (c.needsPick) DropdownMenuItem(text = { Text(stringResource(R.string.pick_again)) }, onClick = { menu = false; actions.onRepick(c) })
                if (c.available) {
                    DropdownMenuItem(text = { Text(stringResource(R.string.rename_recolor)) }, onClick = { menu = false; actions.onEdit(c) })
                    DropdownMenuItem(text = { Text(stringResource(R.string.trash)) }, onClick = { menu = false; actions.onTrash(c) })
                    if (c.conflicts > 0) DropdownMenuItem(text = { Text(stringResource(R.string.conflicts_title)) }, onClick = { menu = false; actions.onConflicts(c) })
                }
                DropdownMenuItem(text = { Text(stringResource(R.string.remove_calendar)) }, onClick = { menu = false; actions.onRemove(c) })
            }
        }
    }
}

/** The second line of a calendar in the panel: why it is unavailable, or its warnings and conflicts. */
@Composable
private fun calendarStatus(c: CalendarEntry): String? {
    if (c.error != null) return stringResource(R.string.calendar_unavailable, c.error)
    val parts = ArrayList<String>()
    if (c.conflicts > 0) parts += stringResource(R.string.conflicts_count, c.conflicts)
    if (c.warnings > 0) parts += stringResource(R.string.warnings_count, c.warnings)
    return parts.takeIf { it.isNotEmpty() }?.joinToString(" · ")
}
