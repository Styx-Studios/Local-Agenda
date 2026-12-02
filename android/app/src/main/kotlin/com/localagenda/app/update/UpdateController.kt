package com.localagenda.app.update

import android.content.Context
import android.content.Intent
import android.content.SharedPreferences
import android.net.Uri
import android.provider.Settings
import android.util.Log
import com.localagenda.app.BuildConfig
import com.localagenda.app.logic.UpdateOffer
import com.localagenda.app.logic.pickOffer
import java.io.File
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

sealed interface UpdateState {
    data object Idle : UpdateState
    data object Checking : UpdateState
    data object UpToDate : UpdateState
    data class Available(val offer: UpdateOffer) : UpdateState
    data class Downloading(val done: Long, val total: Long) : UpdateState
    /** The APK is checked and handed to the system installer, which may ask for the user's confirmation. */
    data object Installing : UpdateState
    data class NeedsPermission(val offer: UpdateOffer) : UpdateState
    data class Failed(val reason: UpdateFailure) : UpdateState
}

/**
 * The in-app updater: off by default. When the user turns it on it looks for a newer release of this repository
 * (at most once a day on its own, or when asked), and installs it only on request after checking its SHA-256.
 */
class UpdateController(private val context: Context, private val prefs: SharedPreferences, private val scope: CoroutineScope) {
    private val _enabled = MutableStateFlow(prefs.getBoolean(KEY_ENABLED, false))
    val enabled: StateFlow<Boolean> = _enabled.asStateFlow()
    private val _state = MutableStateFlow<UpdateState>(UpdateState.Idle)
    val state: StateFlow<UpdateState> = _state.asStateFlow()

    fun setEnabled(on: Boolean) {
        prefs.edit().putBoolean(KEY_ENABLED, on).apply()
        _enabled.value = on
        if (on) check() else _state.value = UpdateState.Idle
    }

    /** On opening the app: check only when updates are on and the last check is more than a day old. */
    fun checkIfDue() {
        if (!_enabled.value) return
        if (System.currentTimeMillis() - prefs.getLong(KEY_LAST, 0L) < DAY_MS) return
        check()
    }

    fun check() {
        if (_state.value is UpdateState.Checking || _state.value is UpdateState.Downloading) return
        _state.value = UpdateState.Checking
        scope.launch(Dispatchers.IO) {
            try {
                val offer = pickOffer(UpdateNet.fetchLatestJson(), BuildConfig.VERSION_NAME)
                prefs.edit().putLong(KEY_LAST, System.currentTimeMillis()).apply()
                _state.value = if (offer != null) UpdateState.Available(offer) else UpdateState.UpToDate
            } catch (e: CancellationException) {
                throw e
            } catch (e: UpdateException) {
                _state.value = UpdateState.Failed(e.failure)
            } catch (e: Exception) {
                Log.e(TAG, "update check failed", e)
                _state.value = UpdateState.Failed(UpdateFailure.NETWORK)
            }
        }
    }

    fun install(offer: UpdateOffer) {
        if (!UpdateInstaller.canInstall(context)) {
            _state.value = UpdateState.NeedsPermission(offer)
            context.startActivity(
                Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:${context.packageName}")).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
            )
            return
        }
        _state.value = UpdateState.Downloading(0, offer.apkSize)
        scope.launch(Dispatchers.IO) {
            val apk = File(UpdateInstaller.updatesDir(context), "localagenda-android-${offer.version}.apk")
            try {
                UpdateNet.download(offer, apk) { done, total -> _state.value = UpdateState.Downloading(done, total) }
                _state.value = UpdateState.Installing
                UpdateInstaller.install(context, apk)
            } catch (e: CancellationException) {
                throw e
            } catch (e: UpdateException) {
                apk.delete()
                _state.value = UpdateState.Failed(e.failure)
            } catch (e: Exception) {
                Log.e(TAG, "update failed", e)
                apk.delete()
                _state.value = UpdateState.Failed(UpdateFailure.NETWORK)
            }
        }
    }

    private companion object {
        const val TAG = "UpdateController"
        const val KEY_ENABLED = "updates_enabled"
        const val KEY_LAST = "updates_last_check"
        const val DAY_MS = 24L * 60 * 60 * 1000
    }
}
