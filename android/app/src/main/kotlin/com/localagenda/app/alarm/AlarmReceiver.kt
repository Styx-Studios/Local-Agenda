package com.localagenda.app.alarm

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import com.localagenda.app.logic.Alarm

/**
 * The system alarm (FIRE) and the buttons of the notifications (Snooze, Dismiss, Stop). Direct-boot
 * aware: it only touches device-protected storage, so it works before the first unlock.
 */
class AlarmReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        when (intent.action) {
            Scheduler.ACTION_FIRE -> Scheduler.tick(context)
            Notifier.ACTION_SNOOZE -> Notifier.alarmOf(intent)?.let {
                done(context, it)
                Scheduler.snooze(context, it)
            }
            Notifier.ACTION_DISMISS, Notifier.ACTION_STOP -> Notifier.alarmOf(intent)?.let { done(context, it) }
        }
    }

    private fun done(context: Context, alarm: Alarm) {
        context.stopService(Intent(context, AlarmService::class.java))
        Notifier.cancel(context, alarm)
    }
}
