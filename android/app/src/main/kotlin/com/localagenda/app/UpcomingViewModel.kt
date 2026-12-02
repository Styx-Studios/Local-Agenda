package com.localagenda.app

import android.app.Application
import android.content.Context
import android.net.Uri
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.localagenda.app.ffi.AgendaException
import com.localagenda.app.ffi.DirException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

sealed interface UiState {
    data object NoFolder : UiState
    data object Loading : UiState
    data class Ready(val upcoming: Upcoming) : UiState
    data class Failed(val message: String) : UiState
}

class UpcomingViewModel(app: Application) : AndroidViewModel(app) {
    private val prefs = app.getSharedPreferences("agenda", Context.MODE_PRIVATE)
    private val _state = MutableStateFlow<UiState>(UiState.NoFolder)
    val state: StateFlow<UiState> = _state.asStateFlow()

    private val folder: Uri? get() = prefs.getString(KEY_FOLDER, null)?.let(Uri::parse)

    /** The user picked a folder (the persistable grant is taken by the activity). */
    fun setFolder(uri: Uri) {
        prefs.edit().putString(KEY_FOLDER, uri.toString()).apply()
        reload()
    }

    /** Read the folder again (on open, on coming back to the app). */
    fun reload() {
        val tree = folder ?: run {
            _state.value = UiState.NoFolder
            return
        }
        if (_state.value !is UiState.Ready) _state.value = UiState.Loading
        viewModelScope.launch {
            _state.value = withContext(Dispatchers.IO) { read(tree) }
        }
    }

    private fun read(tree: Uri): UiState = try {
        UiState.Ready(readUpcoming(CalendarSource.open(getApplication(), tree)))
    } catch (e: AgendaException) {
        UiState.Failed(e.describe())
    } catch (e: DirException) {
        UiState.Failed(e.describe())
    } catch (e: SecurityException) {
        UiState.Failed(e.message ?: "no permission")
    }

    private companion object {
        const val KEY_FOLDER = "folder"
    }
}

private fun AgendaException.describe(): String = when (this) {
    is AgendaException.NotFound -> this.reason
    is AgendaException.Invalid -> this.reason
    is AgendaException.Refused -> this.reason
    is AgendaException.Io -> this.reason
}

private fun DirException.describe(): String = when (this) {
    is DirException.NotFound -> this.reason
    is DirException.InvalidInput -> this.reason
    is DirException.Other -> this.reason
}
