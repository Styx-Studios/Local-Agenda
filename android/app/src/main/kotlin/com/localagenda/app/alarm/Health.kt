package com.localagenda.app.alarm

import android.app.AlarmManager
import android.app.NotificationManager
import android.content.ActivityNotFoundException
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.PowerManager
import android.provider.Settings
import android.util.Log
import androidx.core.app.NotificationManagerCompat
import com.localagenda.app.logic.LateFire

/** What the system lets the reminders do right now, for the health screen and the banner. */
data class HealthState(
    val exactAlarms: Boolean,
    val notifications: Boolean,
    val batteryUnrestricted: Boolean,
    /** Always true before Android 14, where the permission does not exist. */
    val fullScreen: Boolean,
    val dndAccess: Boolean,
    val xiaomi: Boolean,
    val late: List<LateFire>,
    val ringCalendars: Set<String>,
) {
    /** The two things without which reminders do not work (or come late); they raise the banner. */
    val problems: List<Problem>
        get() = buildList {
            if (!notifications) add(Problem.NOTIFICATIONS)
            if (!exactAlarms) add(Problem.EXACT)
        }

    enum class Problem { NOTIFICATIONS, EXACT }
}

object Health {
    private const val TAG = "Health"

    fun read(context: Context): HealthState {
        val am = context.getSystemService(AlarmManager::class.java)
        val nm = context.getSystemService(NotificationManager::class.java)
        val power = context.getSystemService(PowerManager::class.java)
        val store = ReminderStore(context)
        return HealthState(
            exactAlarms = Build.VERSION.SDK_INT < 31 || am.canScheduleExactAlarms(),
            notifications = NotificationManagerCompat.from(context).areNotificationsEnabled(),
            batteryUnrestricted = power.isIgnoringBatteryOptimizations(context.packageName),
            fullScreen = Build.VERSION.SDK_INT < 34 || nm.canUseFullScreenIntent(),
            dndAccess = nm.isNotificationPolicyAccessGranted,
            xiaomi = isXiaomi(),
            late = store.lateFires().reversed(),
            ringCalendars = store.ringCalendars(),
        )
    }

    fun isXiaomi(): Boolean = Build.MANUFACTURER.lowercase() in setOf("xiaomi", "redmi", "poco")

    private fun appUri(context: Context) = Uri.parse("package:${context.packageName}")

    /** Open the settings screen for [what]; a phone that has no such screen gets the app's own details page. */
    fun open(context: Context, what: Target) {
        val primary = when (what) {
            Target.EXACT -> if (Build.VERSION.SDK_INT >= 31) Intent(Settings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM, appUri(context)) else null
            Target.NOTIFICATIONS -> Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName)
            // The list of apps, not the one-tap request dialog: that dialog is restricted by store policy.
            Target.BATTERY -> Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS)
            Target.FULL_SCREEN -> if (Build.VERSION.SDK_INT >= 34) Intent(Settings.ACTION_MANAGE_APP_USE_FULL_SCREEN_INTENT, appUri(context)) else null
            Target.DND -> Intent(Settings.ACTION_NOTIFICATION_POLICY_ACCESS_SETTINGS)
            Target.XIAOMI_AUTOSTART -> Intent().setComponent(ComponentName("com.miui.securitycenter", "com.miui.permcenter.autostart.AutoStartManagementActivity"))
            Target.XIAOMI_BATTERY -> Intent().setComponent(ComponentName("com.miui.powerkeeper", "com.miui.powerkeeper.ui.HiddenAppsConfigActivity"))
                .putExtra("package_name", context.packageName).putExtra("package_label", "Local Agenda")
        }
        val details = Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, appUri(context))
        for (intent in listOfNotNull(primary, details)) {
            try {
                context.startActivity(intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
                return
            } catch (e: ActivityNotFoundException) {
                Log.w(TAG, "no screen for $what, trying the next", e)
            } catch (e: SecurityException) {
                // MIUI screens can refuse a caller that is not the system; the details page is the fallback.
                Log.w(TAG, "screen for $what refused", e)
            }
        }
    }

    enum class Target { EXACT, NOTIFICATIONS, BATTERY, FULL_SCREEN, DND, XIAOMI_AUTOSTART, XIAOMI_BATTERY }
}
