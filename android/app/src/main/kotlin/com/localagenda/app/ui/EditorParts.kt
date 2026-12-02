package com.localagenda.app.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import com.localagenda.app.R
import com.localagenda.app.logic.Before
import com.localagenda.app.logic.EndKind
import com.localagenda.app.logic.Freq
import com.localagenda.app.logic.ParsedRule
import com.localagenda.app.logic.REMINDER_PRESETS
import com.localagenda.app.logic.RecurrenceForm
import com.localagenda.app.logic.ReminderUnit
import com.localagenda.app.logic.minutesOf
import com.localagenda.app.logic.partsOf
import java.time.LocalDate
import java.time.LocalTime

/** A read-only field that opens a menu of [options]. */
@Composable
fun <T> DropdownField(label: String, value: String, options: List<Pair<T, String>>, onSelect: (T) -> Unit, modifier: Modifier = Modifier) {
    var open by remember { mutableStateOf(false) }
    Box(modifier) {
        OutlinedTextField(value, {}, readOnly = true, label = { Text(label) }, modifier = Modifier.fillMaxWidth(), singleLine = true)
        Box(Modifier.matchParentSize().clickable { open = true })
        DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            for ((v, text) in options) DropdownMenuItem(text = { Text(text) }, onClick = { open = false; onSelect(v) })
        }
    }
}

/** A date button and (when [time] is not null) a time button. */
@Composable
fun DateTimeRow(label: String, date: LocalDate, time: LocalTime?, onDate: (LocalDate) -> Unit, onTime: (LocalTime) -> Unit) {
    val locale = currentLocale()
    var pickDate by remember { mutableStateOf(false) }
    var pickTime by remember { mutableStateOf(false) }
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(label, Modifier.padding(end = 4.dp).weight(0.6f), style = MaterialTheme.typography.bodyMedium)
        FilledTonalButton(onClick = { pickDate = true }, modifier = Modifier.weight(1.6f)) { Text(formatDateLong(date, locale), maxLines = 1) }
        if (time != null) FilledTonalButton(onClick = { pickTime = true }, modifier = Modifier.weight(1f)) { Text(formatTime(time, locale), maxLines = 1) }
    }
    if (pickDate) DatePickerSheet(date, onDate) { pickDate = false }
    if (pickTime && time != null) TimePickerSheet(time, onTime) { pickTime = false }
}

/** "10 minutes before", "At the start", "1 day after". */
@Composable
fun reminderLabel(minutes: Int): String {
    val p = partsOf(minutes)
    if (p.timing == Before.AT) return stringResource(R.string.reminder_at_start)
    val before = p.timing == Before.BEFORE
    val plural = when (p.unit) {
        ReminderUnit.MINUTES -> if (before) R.plurals.reminder_before_minutes else R.plurals.reminder_after_minutes
        ReminderUnit.HOURS -> if (before) R.plurals.reminder_before_hours else R.plurals.reminder_after_hours
        ReminderUnit.DAYS -> if (before) R.plurals.reminder_before_days else R.plurals.reminder_after_days
        ReminderUnit.WEEKS -> if (before) R.plurals.reminder_before_weeks else R.plurals.reminder_after_weeks
    }
    return pluralStringResource(plural, p.value, p.value)
}

@Composable
fun RemindersSection(reminders: List<Int>, onAdd: (Int) -> Unit, onRemove: (Int) -> Unit) {
    var dialog by remember { mutableStateOf(false) }
    Column {
        Text(stringResource(R.string.reminders), style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.primary)
        for (m in reminders) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(reminderLabel(m), Modifier.weight(1f))
                IconButton(onClick = { onRemove(m) }) { Icon(Icons.Filled.Close, stringResource(R.string.remove)) }
            }
        }
        TextButton(onClick = { dialog = true }) { Text(stringResource(R.string.add_reminder)) }
    }
    if (dialog) ReminderDialog(onPick = { dialog = false; onAdd(it) }, onDismiss = { dialog = false })
}

@Composable
private fun ReminderDialog(onPick: (Int) -> Unit, onDismiss: () -> Unit) {
    var value by remember { mutableStateOf("") }
    var unit by remember { mutableStateOf(ReminderUnit.MINUTES) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(stringResource(R.string.add_reminder)) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                for (m in REMINDER_PRESETS) TextButton(onClick = { onPick(m) }, modifier = Modifier.fillMaxWidth()) { Text(reminderLabel(m), Modifier.fillMaxWidth()) }
                Text(stringResource(R.string.custom), style = MaterialTheme.typography.labelMedium)
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                    OutlinedTextField(
                        value, { value = it.filter(Char::isDigit).take(4) }, singleLine = true,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number), modifier = Modifier.weight(1f),
                    )
                    for (u in listOf(ReminderUnit.MINUTES, ReminderUnit.HOURS, ReminderUnit.DAYS)) {
                        FilterChip(unit == u, { unit = u }, label = { Text(unitLetter(u)) })
                    }
                }
            }
        },
        confirmButton = {
            val n = value.toIntOrNull()
            TextButton(onClick = { n?.let { onPick(minutesOf(it, unit)) } }, enabled = n != null) { Text(stringResource(R.string.add)) }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text(stringResource(R.string.cancel)) } },
    )
}

@Composable
private fun unitLetter(u: ReminderUnit): String = stringResource(
    when (u) {
        ReminderUnit.MINUTES -> R.string.unit_min
        ReminderUnit.HOURS -> R.string.unit_hour
        ReminderUnit.DAYS -> R.string.unit_day
        ReminderUnit.WEEKS -> R.string.unit_week
    },
)

/** The simple repeat: none/daily/weekly/monthly/yearly with an optional end; a custom rule is shown, not edited. */
@Composable
fun RecurrenceSection(rule: ParsedRule, onChange: (ParsedRule) -> Unit) {
    val form = (rule as? ParsedRule.Simple)?.form ?: RecurrenceForm()
    val custom = rule as? ParsedRule.Custom
    val options = listOf(
        Freq.NONE to stringResource(R.string.rec_none),
        Freq.DAILY to stringResource(R.string.rec_daily),
        Freq.WEEKLY to stringResource(R.string.rec_weekly),
        Freq.MONTHLY to stringResource(R.string.rec_monthly),
        Freq.YEARLY to stringResource(R.string.rec_yearly),
    )
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        DropdownField(
            label = stringResource(R.string.repeat),
            value = if (custom != null) stringResource(R.string.rec_custom) else options.first { it.first == form.freq }.second,
            options = options,
            onSelect = { f -> onChange(ParsedRule.Simple(RecurrenceForm(f))) },
        )
        if (custom != null) {
            Text(custom.raw, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Text(stringResource(R.string.rec_custom_kept), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        } else if (form.freq != Freq.NONE) {
            RecurrenceEnd(form) { onChange(ParsedRule.Simple(it)) }
        }
    }
}

@Composable
private fun RecurrenceEnd(form: RecurrenceForm, onChange: (RecurrenceForm) -> Unit) {
    val locale = currentLocale()
    var pickDate by remember { mutableStateOf(false) }
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        FilterChip(form.end == EndKind.NEVER, { onChange(form.copy(end = EndKind.NEVER)) }, label = { Text(stringResource(R.string.rec_end_never)) })
        FilterChip(form.end == EndKind.UNTIL, { onChange(form.copy(end = EndKind.UNTIL, until = form.until ?: LocalDate.now().plusMonths(1))) }, label = { Text(stringResource(R.string.rec_end_until)) })
        FilterChip(form.end == EndKind.COUNT, { onChange(form.copy(end = EndKind.COUNT, count = form.count ?: 10)) }, label = { Text(stringResource(R.string.rec_end_count)) })
    }
    when (form.end) {
        EndKind.UNTIL -> form.until?.let { OutlinedButton(onClick = { pickDate = true }) { Text(formatDateLong(it, locale)) } }
        EndKind.COUNT -> OutlinedTextField(
            form.count?.toString().orEmpty(), { t -> onChange(form.copy(count = t.filter(Char::isDigit).take(4).toIntOrNull())) },
            label = { Text(stringResource(R.string.rec_times)) }, singleLine = true,
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
        )
        EndKind.NEVER -> Unit
    }
    if (pickDate) DatePickerSheet(form.until ?: LocalDate.now(), { onChange(form.copy(until = it)) }) { pickDate = false }
}
