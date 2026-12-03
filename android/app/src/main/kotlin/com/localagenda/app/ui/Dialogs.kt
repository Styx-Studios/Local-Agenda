package com.localagenda.app.ui

import android.text.format.DateFormat
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TimePicker
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.material3.rememberTimePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.localagenda.app.R
import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneOffset

@Composable
fun ConfirmDialog(title: String, text: String, confirm: String, onConfirm: () -> Unit, onDismiss: () -> Unit) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = { Text(text) },
        confirmButton = { TextButton(onClick = onConfirm) { Text(confirm) } },
        dismissButton = { TextButton(onClick = onDismiss) { Text(stringResource(R.string.cancel)) } },
    )
}

/** Open a folder that already holds a calendar, make a new one, or subscribe to one by link. */
@Composable
fun AddCalendarDialog(onPick: () -> Unit, onCreate: () -> Unit, onSubscribe: () -> Unit, onDismiss: () -> Unit) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(stringResource(R.string.add_calendar)) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(stringResource(R.string.add_calendar_text))
                TextButton(onClick = onSubscribe) { Text(stringResource(R.string.subscribe_by_link)) }
            }
        },
        confirmButton = { TextButton(onClick = onPick) { Text(stringResource(R.string.pick_folder)) } },
        dismissButton = { TextButton(onClick = onCreate) { Text(stringResource(R.string.create_calendar)) } },
    )
}

/** Name and color of a calendar (new or existing). */
@Composable
fun CalendarInfoDialog(
    title: String,
    confirm: String,
    initialName: String,
    initialColor: String,
    onConfirm: (name: String, color: String) -> Unit,
    onDismiss: () -> Unit,
    hint: String? = null,
) {
    var name by remember { mutableStateOf(initialName) }
    var color by remember { mutableStateOf(initialColor) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                hint?.let { Text(it, style = MaterialTheme.typography.bodySmall) }
                OutlinedTextField(name, { name = it }, label = { Text(stringResource(R.string.name)) }, singleLine = true, modifier = Modifier.fillMaxWidth())
                ColorPicker(color) { color = it }
            }
        },
        confirmButton = { TextButton(onClick = { onConfirm(name, color) }, enabled = name.isNotBlank()) { Text(confirm) } },
        dismissButton = { TextButton(onClick = onDismiss) { Text(stringResource(R.string.cancel)) } },
    )
}

/**
 * Subscribe to a calendar by link: the link (`https://` or `webcal://`), a name, a color and how often to fetch it.
 * The folder is chosen next. A link the core refuses (`http://`, no host, ...) shows why and keeps the dialog open.
 */
@Composable
fun SubscribeDialog(onConfirm: (url: String, name: String, color: String, minutes: UInt) -> Unit, onDismiss: () -> Unit) {
    var url by remember { mutableStateOf("") }
    var name by remember { mutableStateOf("") }
    var color by remember { mutableStateOf(CalendarColors[3 % CalendarColors.size]) }
    var minutes by remember { mutableStateOf(com.localagenda.app.logic.DEFAULT_SUBSCRIPTION_MINUTES) }
    var bad by remember { mutableStateOf<String?>(null) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(stringResource(R.string.subscribe_title)) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                OutlinedTextField(
                    url, { url = it; bad = null }, label = { Text(stringResource(R.string.subscribe_link)) }, singleLine = true,
                    isError = bad != null, supportingText = bad?.let { { Text(it) } }, modifier = Modifier.fillMaxWidth(),
                )
                OutlinedTextField(name, { name = it }, label = { Text(stringResource(R.string.name)) }, singleLine = true, modifier = Modifier.fillMaxWidth())
                ColorPicker(color) { color = it }
                Text(stringResource(R.string.refresh_every), style = MaterialTheme.typography.labelLarge)
                Column {
                    for (m in com.localagenda.app.logic.SUBSCRIPTION_INTERVALS) {
                        Row(Modifier.fillMaxWidth().clickable { minutes = m }, verticalAlignment = Alignment.CenterVertically) {
                            RadioButton(selected = minutes == m, onClick = { minutes = m })
                            Text(stringResource(intervalLabel(m)))
                        }
                    }
                }
                Text(stringResource(R.string.subscribe_hint), style = MaterialTheme.typography.bodySmall)
            }
        },
        confirmButton = {
            val refused = stringResource(R.string.subscribe_bad_link)
            TextButton(onClick = {
                try {
                    onConfirm(com.localagenda.app.ffi.subscriptionUrl(url), name.trim(), color, minutes)
                } catch (e: com.localagenda.app.ffi.AgendaException) {
                    bad = refused
                }
            }, enabled = url.isNotBlank() && name.isNotBlank()) { Text(stringResource(R.string.choose_folder)) }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text(stringResource(R.string.cancel)) } },
    )
}

private fun intervalLabel(minutes: UInt): Int = when (minutes) {
    60u -> R.string.every_hour
    720u -> R.string.every_12_hours
    1440u -> R.string.every_day
    else -> R.string.every_6_hours
}

@Composable
private fun ColorPicker(selected: String, onPick: (String) -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        for (row in CalendarColors.chunked(4)) {
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                for (hex in row) {
                    val on = hex.equals(selected, ignoreCase = true)
                    Box(
                        Modifier.size(36.dp).clip(CircleShape).background(parseColor(hex))
                            .border(if (on) BorderStroke(3.dp, MaterialTheme.colorScheme.onSurface) else BorderStroke(0.dp, androidx.compose.ui.graphics.Color.Transparent), CircleShape)
                            .clickable { onPick(hex) },
                    )
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DatePickerSheet(initial: LocalDate, onPick: (LocalDate) -> Unit, onDismiss: () -> Unit) {
    val state = rememberDatePickerState(initialSelectedDateMillis = initial.atStartOfDay().toInstant(ZoneOffset.UTC).toEpochMilli())
    DatePickerDialog(
        onDismissRequest = onDismiss,
        confirmButton = {
            TextButton(onClick = {
                state.selectedDateMillis?.let { onPick(Instant.ofEpochMilli(it).atZone(ZoneOffset.UTC).toLocalDate()) }
                onDismiss()
            }) { Text(stringResource(R.string.ok)) }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text(stringResource(R.string.cancel)) } },
    ) { DatePicker(state) }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TimePickerSheet(initial: LocalTime, onPick: (LocalTime) -> Unit, onDismiss: () -> Unit) {
    val context = LocalContext.current
    val state = rememberTimePickerState(initial.hour, initial.minute, DateFormat.is24HourFormat(context))
    AlertDialog(
        onDismissRequest = onDismiss,
        confirmButton = { TextButton(onClick = { onPick(LocalTime.of(state.hour, state.minute)); onDismiss() }) { Text(stringResource(R.string.ok)) } },
        dismissButton = { TextButton(onClick = onDismiss) { Text(stringResource(R.string.cancel)) } },
        text = { Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) { Spacer(Modifier.height(8.dp)); TimePicker(state) } },
    )
}
