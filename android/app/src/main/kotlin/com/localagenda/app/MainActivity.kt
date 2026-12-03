package com.localagenda.app

import android.Manifest
import android.content.ActivityNotFoundException
import android.content.pm.PackageManager
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.util.Log
import android.widget.Toast
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.appcompat.app.AppCompatActivity
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.core.content.FileProvider
import androidx.lifecycle.lifecycleScope
import com.localagenda.app.alarm.Health
import com.localagenda.app.alarm.Notifier
import com.localagenda.app.logic.readCapped
import com.localagenda.app.ui.AgendaApp
import com.localagenda.app.ui.Pickers
import com.localagenda.app.work.RefreshWorker
import java.io.File
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

class MainActivity : AppCompatActivity() {
    private val model: AgendaViewModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        RefreshWorker.schedule(this)
        setContent {
            // What the folder pickers are for: the first holds the target of "choose a folder",
            // the other two remember what was asked before the picker opened.
            var pendingNew by remember { mutableStateOf<Pair<String, String>?>(null) }
            var pendingRepick by remember { mutableStateOf<String?>(null) }
            var pendingSubscription by remember { mutableStateOf<PendingSubscription?>(null) }
            val addFolder = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
                uri?.let { if (persist(it)) model.addCalendar(it) }
            }
            val newParent = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
                val ask = pendingNew
                pendingNew = null
                if (uri != null && ask != null && persist(uri)) model.createCalendar(uri, ask.first, ask.second)
            }
            val subscriptionParent = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
                val ask = pendingSubscription
                pendingSubscription = null
                if (uri != null && ask != null && persist(uri)) model.subscribe(uri, ask.name, ask.color, ask.url, ask.minutes)
            }
            val repick = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
                val key = pendingRepick
                pendingRepick = null
                if (uri != null && key != null && persist(uri)) model.repick(key, uri)
            }
            val notifications = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { model.refreshHealth() }
            // Denied twice, Android no longer shows the dialog: the health screen's button then opens the settings.
            val askFromHealth = {
                if (checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED || !shouldShowRequestPermissionRationale(Manifest.permission.POST_NOTIFICATIONS) && getSharedPreferences("agenda", MODE_PRIVATE).getBoolean(ASKED_NOTIFICATIONS, false)) {
                    Health.open(this, Health.Target.NOTIFICATIONS)
                } else {
                    notifications.launch(Manifest.permission.POST_NOTIFICATIONS)
                }
            }
            LaunchedEffect(Unit) { askNotificationsOnce { notifications.launch(Manifest.permission.POST_NOTIFICATIONS) } }
            val pickers = Pickers(
                askNotifications = askFromHealth,
                addFolder = { addFolder.launch(null) },
                newCalendar = { name, color -> pendingNew = name to color; newParent.launch(null) },
                newSubscription = { url, name, color, minutes -> pendingSubscription = PendingSubscription(url, name, color, minutes); subscriptionParent.launch(null) },
                repick = { key -> pendingRepick = key; repick.launch(null) },
            )
            AgendaApp(model, pickers, onShare = ::shareEvent)
        }
        if (savedInstanceState == null) handleIncoming(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleIncoming(intent)
    }

    override fun onResume() {
        super.onResume()
        // The folder may have changed under us (a sync tool): read it again on coming back.
        model.reload()
        model.refreshHealth()
    }

    /** Ask for the notification permission (Android 13+) the first time only; later it is on the health screen. */
    private fun askNotificationsOnce(ask: () -> Unit) {
        if (Build.VERSION.SDK_INT < 33) return
        if (checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED) return
        val prefs = getSharedPreferences("agenda", MODE_PRIVATE)
        if (prefs.getBoolean(ASKED_NOTIFICATIONS, false)) return
        prefs.edit().putBoolean(ASKED_NOTIFICATIONS, true).apply()
        ask()
    }

    /** Keep the grant across restarts; false (and a message) when the provider refuses. */
    private fun persist(tree: Uri): Boolean = try {
        contentResolver.takePersistableUriPermission(tree, Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
        true
    } catch (e: SecurityException) {
        Log.e(TAG, "cannot keep the permission for $tree", e)
        Toast.makeText(this, getString(R.string.msg_error, e.message ?: e.javaClass.simpleName), Toast.LENGTH_LONG).show()
        false
    }

    // ── Share an event as .ics ───────────────────────────────────────────────────────────────────

    private fun shareEvent(calendar: String, file: String) {
        lifecycleScope.launch {
            try {
                val text = model.exportFile(calendar, file)
                val uri = withContext(Dispatchers.IO) { writeShareFile(file, text) }
                val send = Intent(Intent.ACTION_SEND).apply {
                    type = "text/calendar"
                    putExtra(Intent.EXTRA_STREAM, uri)
                    addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                }
                startActivity(Intent.createChooser(send, getString(R.string.share)))
            } catch (e: IOException) {
                fail("cannot share $file", e)
            } catch (e: ActivityNotFoundException) {
                fail("no app to share $file with", e)
            } catch (e: com.localagenda.app.ffi.AgendaException) {
                fail("cannot export $file", e)
            }
        }
    }

    private fun writeShareFile(name: String, text: String): Uri {
        val dir = File(cacheDir, "share").apply { mkdirs() }
        val safe = name.replace(Regex("[^A-Za-z0-9._-]"), "_").ifBlank { "event.ics" }
        val out = File(dir, if (safe.endsWith(".ics")) safe else "$safe.ics")
        out.writeText(text)
        return FileProvider.getUriForFile(this, "$packageName.fileprovider", out)
    }

    // ── Receive an .ics from another app ─────────────────────────────────────────────────────────

    private fun handleIncoming(intent: Intent?) {
        // A reminder notification was tapped: show that event (handled once, like an incoming file).
        val uid = intent?.getStringExtra(Notifier.EXTRA_UID)
        val calendar = intent?.getStringExtra(Notifier.EXTRA_CALENDAR)
        if (!uid.isNullOrEmpty() && !calendar.isNullOrEmpty()) {
            setIntent(Intent(this, MainActivity::class.java))
            model.openEvent(calendar, uid)
            return
        }
        val uri = when (intent?.action) {
            Intent.ACTION_VIEW -> intent.data
            Intent.ACTION_SEND -> @Suppress("DEPRECATION") intent.getParcelableExtra(Intent.EXTRA_STREAM) as? Uri
            else -> null
        } ?: return
        // Handled once: a rotation or a resume must not offer the same file again.
        setIntent(Intent(this, MainActivity::class.java))
        lifecycleScope.launch {
            try {
                val text = withContext(Dispatchers.IO) { readText(uri) }
                model.offerImport(text)
            } catch (e: IOException) {
                fail("cannot read $uri", e)
            }
        }
    }

    private fun readText(uri: Uri): String {
        val input = contentResolver.openInputStream(uri) ?: throw IOException("cannot open $uri")
        input.use {
            val bytes = readCapped(it, MAX_ICS_BYTES)
            if (bytes.size > MAX_ICS_BYTES) throw IOException("the file is too big for a calendar")
            return String(bytes, Charsets.UTF_8)
        }
    }

    private fun fail(what: String, e: Exception) {
        Log.e(TAG, what, e)
        Toast.makeText(this, getString(R.string.msg_error, e.message ?: e.javaClass.simpleName), Toast.LENGTH_LONG).show()
    }

    /** What "Subscribe by link" asked before the folder picker opened. */
    private data class PendingSubscription(val url: String, val name: String, val color: String, val minutes: UInt)

    private companion object {
        const val TAG = "MainActivity"
        const val ASKED_NOTIFICATIONS = "asked_notifications"
        const val MAX_ICS_BYTES = 8 * 1024 * 1024
    }
}
