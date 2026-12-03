package com.localagenda.app.alarm

import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.localagenda.app.R
import com.localagenda.app.logic.Alarm
import com.localagenda.app.logic.encodeSchedule

/** The full-screen face of a ringing alarm: the title, Snooze and Stop; shown over the lock screen. */
class AlarmActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O_MR1) {
            setShowWhenLocked(true)
            setTurnScreenOn(true)
        } else {
            // Android 8.0 has only the window flags (the calls above came in 8.1).
            @Suppress("DEPRECATION")
            window.addFlags(WindowManager.LayoutParams.FLAG_SHOW_WHEN_LOCKED or WindowManager.LayoutParams.FLAG_TURN_SCREEN_ON)
        }
        val alarm = Notifier.alarmOf(intent)
        if (alarm == null) {
            finish()
            return
        }
        setContent {
            MaterialTheme {
                Surface(Modifier.fillMaxSize()) {
                    Column(Modifier.fillMaxSize().padding(32.dp), verticalArrangement = Arrangement.Center, horizontalAlignment = Alignment.CenterHorizontally) {
                        Text(alarm.title.ifBlank { stringResource(R.string.no_title) }, style = MaterialTheme.typography.headlineLarge)
                        if (alarm.calendarName.isNotBlank()) Text(alarm.calendarName, style = MaterialTheme.typography.titleMedium)
                        Spacer(Modifier.height(48.dp))
                        Button(onClick = { send(Notifier.ACTION_STOP, alarm) }, modifier = Modifier.fillMaxWidth()) { Text(stringResource(R.string.stop)) }
                        Spacer(Modifier.height(12.dp))
                        OutlinedButton(onClick = { send(Notifier.ACTION_SNOOZE, alarm) }, modifier = Modifier.fillMaxWidth()) { Text(stringResource(R.string.snooze_10)) }
                    }
                }
            }
        }
    }

    private fun send(action: String, alarm: Alarm) {
        sendBroadcast(Intent(this, AlarmReceiver::class.java).setAction(action).putExtra(Notifier.EXTRA_ALARM, encodeSchedule(listOf(alarm))))
        finish()
    }
}
