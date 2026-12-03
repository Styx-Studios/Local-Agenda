package com.localagenda.app.alarm

import android.app.Notification
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import android.util.Log
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import com.localagenda.app.MainActivity
import com.localagenda.app.R
import com.localagenda.app.deviceZone
import com.localagenda.app.logic.Alarm
import com.localagenda.app.logic.decodeSchedule
import com.localagenda.app.logic.encodeSchedule
import java.time.Instant
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle

/** Shows an alarm: a plain notification, or the ringing service with a full-screen screen. */
object Notifier {
    private const val TAG = "Notifier"
    const val EXTRA_ALARM = "alarm"
    const val ACTION_SNOOZE = "com.localagenda.app.alarm.SNOOZE"
    const val ACTION_DISMISS = "com.localagenda.app.alarm.DISMISS"
    const val ACTION_STOP = "com.localagenda.app.alarm.STOP"
    const val EXTRA_CALENDAR = "open_calendar"
    const val EXTRA_UID = "open_uid"

    fun notificationId(alarm: Alarm): Int = alarm.id.hashCode()

    fun fire(context: Context, alarm: Alarm) {
        if (alarm.ring) {
            try {
                context.startForegroundService(Intent(context, AlarmService::class.java).putExtra(EXTRA_ALARM, encodeSchedule(listOf(alarm))))
                return
            } catch (e: IllegalStateException) {
                // Not allowed to start a foreground service from here (boot on Android 15, background limits).
                Log.w(TAG, "cannot ring, showing the alarm as a notification", e)
            }
        }
        notify(context, alarm, ringing = false)
    }

    /** Post the notification of [alarm]; [ringing] says the service is playing (Stop button, full screen). */
    fun notify(context: Context, alarm: Alarm, ringing: Boolean) {
        if (!NotificationManagerCompat.from(context).areNotificationsEnabled()) {
            Log.w(TAG, "notifications are off, ${alarm.title} is not shown")
            return
        }
        context.getSystemService(NotificationManager::class.java).notify(notificationId(alarm), build(context, alarm, ringing))
    }

    fun build(context: Context, alarm: Alarm, ringing: Boolean): Notification {
        // The alarm channel is silent (the service plays the sound): an alarm that could not ring falls
        // back to the reminders channel, so it at least makes the notification sound.
        val channel = if (ringing) Channels.alarmChannel(context) else Channels.remindersChannel(context)
        val builder = NotificationCompat.Builder(context, channel)
            .setSmallIcon(R.drawable.ic_stat_reminder)
            .setContentTitle(alarm.title.ifBlank { context.getString(R.string.no_title) })
            .setContentText(describe(context, alarm))
            .setPriority(NotificationCompat.PRIORITY_MAX)
            .setCategory(if (alarm.ring) NotificationCompat.CATEGORY_ALARM else NotificationCompat.CATEGORY_REMINDER)
            .setWhen(alarm.at)
            .setShowWhen(true)
            .setAutoCancel(!ringing)
            .setOngoing(ringing)
            .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
            .setContentIntent(openIntent(context, alarm))
            .addAction(0, context.getString(R.string.snooze_10), action(context, ACTION_SNOOZE, alarm))
            .addAction(0, context.getString(if (ringing) R.string.stop else R.string.dismiss), action(context, if (ringing) ACTION_STOP else ACTION_DISMISS, alarm))
        val fullScreenOk = Build.VERSION.SDK_INT < 34 || context.getSystemService(NotificationManager::class.java).canUseFullScreenIntent()
        if (ringing && fullScreenOk) {
            val screen = PendingIntent.getActivity(
                context, notificationId(alarm),
                Intent(context, AlarmActivity::class.java).putExtra(EXTRA_ALARM, encodeSchedule(listOf(alarm))).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
            )
            builder.setFullScreenIntent(screen, true)
        }
        return builder.build()
    }

    private fun describe(context: Context, alarm: Alarm): String {
        val start = Instant.ofEpochMilli(alarm.eventStartMs).atZone(deviceZone())
        val text = if (alarm.allDay) {
            context.getString(R.string.notif_all_day, DateTimeFormatter.ofLocalizedDate(FormatStyle.MEDIUM).format(start))
        } else {
            DateTimeFormatter.ofLocalizedDateTime(FormatStyle.SHORT).format(start)
        }
        return if (alarm.calendarName.isBlank()) text else context.getString(R.string.notif_text, text, alarm.calendarName)
    }

    private fun openIntent(context: Context, alarm: Alarm): PendingIntent =
        PendingIntent.getActivity(
            context, notificationId(alarm),
            Intent(context, MainActivity::class.java)
                .putExtra(EXTRA_CALENDAR, alarm.calendar).putExtra(EXTRA_UID, alarm.uid)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )

    fun action(context: Context, action: String, alarm: Alarm): PendingIntent =
        PendingIntent.getBroadcast(
            context, notificationId(alarm) xor action.hashCode(),
            Intent(context, AlarmReceiver::class.java).setAction(action).putExtra(EXTRA_ALARM, encodeSchedule(listOf(alarm))),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )

    fun alarmOf(intent: Intent): Alarm? = intent.getStringExtra(EXTRA_ALARM)?.let(::decodeSchedule)?.firstOrNull()

    fun cancel(context: Context, alarm: Alarm) {
        context.getSystemService(NotificationManager::class.java).cancel(notificationId(alarm))
    }
}
