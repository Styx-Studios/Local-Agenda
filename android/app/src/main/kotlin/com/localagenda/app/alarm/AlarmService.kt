package com.localagenda.app.alarm

import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.media.AudioAttributes
import android.media.MediaPlayer
import android.media.RingtoneManager
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.VibrationEffect
import android.os.Vibrator
import android.util.Log
import com.localagenda.app.logic.Alarm
import java.io.IOException

/**
 * Rings a calendar alarm: the default alarm sound in a loop (and vibration) until Snooze or Stop,
 * with the full-screen alarm screen when the system allows it. A foreground service of type
 * `mediaPlayback`: it plays audio, which is what that type is for; `shortService` stops after
 * about three minutes and `specialUse` needs a store justification. It stops itself after
 * [MAX_RING_MS] so a forgotten alarm does not ring all night.
 */
class AlarmService : Service() {
    private var player: MediaPlayer? = null
    private var current: Alarm? = null
    private val handler = Handler(Looper.getMainLooper())

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val alarm = intent?.let(Notifier::alarmOf)
        if (alarm == null) {
            stopSelf()
            return START_NOT_STICKY
        }
        current?.let { Notifier.cancel(this, it) }
        current = alarm
        val notification = Notifier.build(this, alarm, ringing = true)
        try {
            if (Build.VERSION.SDK_INT >= 29) {
                startForeground(Notifier.notificationId(alarm), notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK)
            } else {
                startForeground(Notifier.notificationId(alarm), notification)
            }
        } catch (e: IllegalStateException) {
            Log.w(TAG, "the system does not let the service start; showing a notification", e)
            Notifier.notify(this, alarm, ringing = false)
            stopSelf()
            return START_NOT_STICKY
        }
        play()
        handler.removeCallbacksAndMessages(null)
        handler.postDelayed({ stopSelf() }, MAX_RING_MS)
        return START_NOT_STICKY
    }

    private fun play() {
        player?.release()
        player = null
        try {
            val uri = RingtoneManager.getDefaultUri(RingtoneManager.TYPE_ALARM) ?: RingtoneManager.getDefaultUri(RingtoneManager.TYPE_RINGTONE)
            player = MediaPlayer().apply {
                setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ALARM).setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION).build())
                setDataSource(this@AlarmService, uri)
                isLooping = true
                prepare()
                start()
            }
        } catch (e: IOException) {
            // No sound (before the first unlock the sound file can be out of reach); the screen and vibration remain.
            Log.e(TAG, "cannot play the alarm sound", e)
        } catch (e: IllegalStateException) {
            Log.e(TAG, "cannot play the alarm sound", e)
        }
        @Suppress("DEPRECATION")
        (getSystemService(Context.VIBRATOR_SERVICE) as? Vibrator)?.vibrate(VibrationEffect.createWaveform(longArrayOf(0, 600, 600), 0))
    }

    override fun onDestroy() {
        handler.removeCallbacksAndMessages(null)
        player?.release()
        player = null
        @Suppress("DEPRECATION")
        (getSystemService(Context.VIBRATOR_SERVICE) as? Vibrator)?.cancel()
        super.onDestroy()
    }

    private companion object {
        const val TAG = "AlarmService"
        const val MAX_RING_MS = 10 * 60 * 1000L
    }
}
