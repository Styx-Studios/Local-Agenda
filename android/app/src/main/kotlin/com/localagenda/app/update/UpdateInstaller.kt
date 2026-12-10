package com.localagenda.app.update

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.os.Build
import android.widget.Toast
import androidx.core.content.IntentCompat
import com.localagenda.app.R
import com.localagenda.app.logic.InstallRefusal
import com.localagenda.app.logic.InstallStatus
import java.io.File
import java.io.IOException

/**
 * Hands the downloaded APK to the system installer. Android only accepts it when it is the same package signed
 * with the same certificate as the installed app; when it needs the user's confirmation, [UpdateInstallReceiver]
 * opens the system screen.
 *
 * With [install]'s `skipConfirmation` (Android 12+) the session asks to install without the confirmation screen.
 * Android grants that only when this app installed the version that is running now, so the first update made from
 * here still asks; from the second on the system installs it and kills the process, and the app says on its next
 * start what was installed (see [UpdateController]).
 */
object UpdateInstaller {
    fun updatesDir(context: Context): File = File(context.cacheDir, "updates")

    fun clearDownloads(context: Context) {
        updatesDir(context).listFiles()?.forEach { it.delete() }
    }

    /** Is "install unknown apps" allowed for this app? Without it the system refuses the session. */
    fun canInstall(context: Context): Boolean = context.packageManager.canRequestPackageInstalls()

    fun install(context: Context, apk: File, skipConfirmation: Boolean) {
        val installer = context.packageManager.packageInstaller
        val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL).apply {
            setAppPackageName(context.packageName)
            setSize(apk.length())
            if (skipConfirmation && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED)
            }
        }
        var sessionId = -1
        try {
            sessionId = installer.createSession(params)
            installer.openSession(sessionId).use { session ->
                apk.inputStream().use { input ->
                    session.openWrite("base.apk", 0, apk.length()).use { out ->
                        input.copyTo(out, 64 * 1024)
                        session.fsync(out)
                    }
                }
                session.commit(receiver(context, sessionId).intentSender)
            }
        } catch (e: IOException) {
            abandon(installer, sessionId)
            throw UpdateException(UpdateFailure.INSTALL, cause = e)
        } catch (e: SecurityException) {
            abandon(installer, sessionId)
            throw UpdateException(UpdateFailure.INSTALL, cause = e)
        } finally {
            apk.delete()
        }
    }

    private fun abandon(installer: PackageInstaller, id: Int) {
        if (id < 0) return
        try { installer.abandonSession(id) } catch (_: SecurityException) { /* already closed by the system */ }
    }

    private fun receiver(context: Context, id: Int): PendingIntent {
        val intent = Intent(context, UpdateInstallReceiver::class.java).setAction(UpdateInstallReceiver.ACTION)
        // Mutable: the system fills in the status and the confirmation intent. The intent is explicit (our receiver).
        val flags = PendingIntent.FLAG_UPDATE_CURRENT or if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) PendingIntent.FLAG_MUTABLE else 0
        return PendingIntent.getBroadcast(context, id, intent, flags)
    }
}

/**
 * The result of an install session: a confirmation request opens the system screen, a failure is a toast with the
 * reason in plain words. A failure or a cancel also forgets the pending version, so no "updated" notice follows.
 * Not exported.
 */
class UpdateInstallReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != ACTION) return
        when (val status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)) {
            PackageInstaller.STATUS_PENDING_USER_ACTION -> {
                val confirm = IntentCompat.getParcelableExtra(intent, Intent.EXTRA_INTENT, Intent::class.java) ?: return
                try {
                    context.startActivity(confirm.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
                } catch (_: RuntimeException) {
                    UpdateController.clearPending(context)
                    toast(context, context.getString(R.string.update_error_install))
                }
            }
            PackageInstaller.STATUS_SUCCESS -> UpdateInstaller.clearDownloads(context)
            PackageInstaller.STATUS_FAILURE_ABORTED -> {
                UpdateInstaller.clearDownloads(context)
                UpdateController.clearPending(context)
            }
            else -> {
                UpdateInstaller.clearDownloads(context)
                UpdateController.clearPending(context)
                val text = refusalText(context, InstallStatus.refusal(status), intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE))
                UpdateController.reportRefused(text)
                toast(context, text)
            }
        }
    }

    /** A plain-language reason for the refusal; the system's own text only for reasons we do not know. */
    private fun refusalText(context: Context, refusal: InstallRefusal, systemMessage: String?): String = when (refusal) {
        InstallRefusal.BLOCKED -> context.getString(R.string.update_refused_blocked)
        InstallRefusal.CONFLICT -> context.getString(R.string.update_refused_conflict)
        InstallRefusal.INCOMPATIBLE -> context.getString(R.string.update_refused_incompatible)
        InstallRefusal.INVALID -> context.getString(R.string.update_refused_invalid)
        InstallRefusal.STORAGE -> context.getString(R.string.update_refused_storage)
        InstallRefusal.TIMEOUT -> context.getString(R.string.update_refused_timeout)
        InstallRefusal.OTHER ->
            if (systemMessage.isNullOrBlank()) context.getString(R.string.update_error_install)
            else context.getString(R.string.update_refused_other, systemMessage)
    }

    private fun toast(context: Context, text: String) {
        Toast.makeText(context, context.getString(R.string.update_failed_notice, text), Toast.LENGTH_LONG).show()
    }

    companion object {
        const val ACTION = "com.localagenda.app.UPDATE_INSTALL_STATUS"
    }
}
