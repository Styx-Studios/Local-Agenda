package com.localagenda.app.alarm

import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import android.media.AudioAttributes
import android.media.RingtoneManager
import com.localagenda.app.R

object Channels {
    const val REMINDERS = "reminders"
    private const val ALARM = "alarm"
    private const val ALARM_DND = "alarm_dnd"

    /**
     * The alarm channel in use. A channel's "bypass Do Not Disturb" can only be set when it is made,
     * and only takes effect with Do Not Disturb access: so with access the app uses a second channel
     * made with the bypass, and without it the plain one.
     */
    fun alarmChannel(context: Context): String {
        val nm = context.getSystemService(NotificationManager::class.java)
        val bypass = nm.isNotificationPolicyAccessGranted
        val id = if (bypass) ALARM_DND else ALARM
        if (nm.getNotificationChannel(id) == null) {
            val channel = NotificationChannel(id, context.getString(R.string.channel_alarm), NotificationManager.IMPORTANCE_HIGH).apply {
                description = context.getString(R.string.channel_alarm_desc)
                // The service plays the sound itself (in a loop); the notification stays silent.
                setSound(null, null)
                enableVibration(false)
                if (bypass) setBypassDnd(true)
                lockscreenVisibility = android.app.Notification.VISIBILITY_PUBLIC
            }
            nm.createNotificationChannel(channel)
        }
        return id
    }

    fun remindersChannel(context: Context): String {
        val nm = context.getSystemService(NotificationManager::class.java)
        if (nm.getNotificationChannel(REMINDERS) == null) {
            val channel = NotificationChannel(REMINDERS, context.getString(R.string.channel_reminders), NotificationManager.IMPORTANCE_HIGH).apply {
                description = context.getString(R.string.channel_reminders_desc)
                setSound(
                    RingtoneManager.getDefaultUri(RingtoneManager.TYPE_NOTIFICATION),
                    AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_NOTIFICATION).setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION).build(),
                )
                enableVibration(true)
            }
            nm.createNotificationChannel(channel)
        }
        return REMINDERS
    }
}
