package com.localagenda.app.alarm

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.UserManager
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.WorkManager
import com.localagenda.app.work.RefreshWorker

/**
 * Boot (also before the first unlock), time and zone changes and an app update: mend the alarm
 * chain from the device-protected schedule. After a time or zone change the planned instants may
 * be wrong (all-day events and floating times follow the zone), so when the phone is unlocked the
 * calendars are read again too.
 */
class RearmReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        Scheduler.tick(context)
        val changed = intent.action == Intent.ACTION_TIME_CHANGED || intent.action == Intent.ACTION_TIMEZONE_CHANGED
        if (changed && context.getSystemService(UserManager::class.java).isUserUnlocked) {
            WorkManager.getInstance(context).enqueue(OneTimeWorkRequestBuilder<RefreshWorker>().build())
        }
    }
}
