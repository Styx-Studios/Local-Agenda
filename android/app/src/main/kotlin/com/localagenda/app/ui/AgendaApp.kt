package com.localagenda.app.ui

import android.content.Context
import androidx.activity.compose.BackHandler
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import com.localagenda.app.AgendaViewModel
import com.localagenda.app.Screen

/** The screen on top, and the snackbar that every screen shares (errors, delete with Undo). */
@Composable
fun AgendaApp(vm: AgendaViewModel, pickers: Pickers, onShare: (calendar: String, file: String) -> Unit) {
    val screen by vm.screen.collectAsState()
    val state by vm.state.collectAsState()
    val snackbar = remember { SnackbarHostState() }
    val context: Context = LocalContext.current

    LaunchedEffect(vm) {
        vm.messages.collect { msg ->
            snackbar.currentSnackbarData?.dismiss()
            val text = context.getString(msg.res, *msg.args.toTypedArray())
            val undo = msg.undo
            val canUndo = undo != null || msg.reopen != null
            val result = snackbar.showSnackbar(
                message = text,
                actionLabel = if (canUndo) context.getString(com.localagenda.app.R.string.undo) else null,
                // Short (about 4 s) even with Undo: Long kept the bar up for 10 s, in the way of the next tap.
                duration = SnackbarDuration.Short,
            )
            if (result == SnackbarResult.ActionPerformed) {
                if (undo != null) vm.undo(undo)
                msg.reopen?.let(vm::reopenTask)
            }
        }
    }

    BackHandler(enabled = screen != Screen.Main) { vm.back() }
    LaunchedEffect(Unit) { vm.updater.checkIfDue() }

    // Follow the system 12h/24h setting (read here so a change is picked up when the app is composed again).
    ClockStyle.is24 = android.text.format.DateFormat.is24HourFormat(context)
    AgendaTheme(state.theme) {
        when (val s = screen) {
            Screen.Main -> MainScreen(vm, pickers, snackbar)
            is Screen.EditEvent -> EventEditorScreen(vm, s, snackbar, onShare)
            is Screen.EditTask -> TaskEditorScreen(vm, s, snackbar)
            is Screen.Trash -> TrashScreen(vm, s, snackbar)
            is Screen.Conflicts -> ConflictsScreen(vm, s, snackbar)
            Screen.Settings -> SettingsScreen(vm)
            Screen.Health -> HealthScreen(vm, pickers, snackbar)
            is Screen.ImportInto -> ImportScreen(vm, s)
        }
    }
}
