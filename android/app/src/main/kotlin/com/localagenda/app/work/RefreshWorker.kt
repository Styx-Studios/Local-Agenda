package com.localagenda.app.work

import android.content.Context
import androidx.work.CoroutineWorker
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import com.localagenda.app.alarm.Scheduler
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * Every 15 minutes: refresh the subscriptions that are due (the only network of a calendar, and only for links the
 * user subscribed to), then read each calendar folder (the parse index stays warm, a broken folder or a lost
 * permission shows up early) and plan the reminders of the next days again, which also mends the alarm chain if
 * anything broke it; the copy in the system calendar (when on) follows the folders and its window moves forward.
 * Apart from subscriptions it changes nothing in the folders.
 */
class RefreshWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork(): Result = withContext(Dispatchers.IO) {
        Subscriptions.refresh(applicationContext)
        Scheduler.recomputeFromCalendars(applicationContext)
        Result.success()
    }

    companion object {
        private const val NAME = "refresh-calendars"

        fun schedule(context: Context) {
            val request = PeriodicWorkRequestBuilder<RefreshWorker>(15, TimeUnit.MINUTES).build()
            WorkManager.getInstance(context).enqueueUniquePeriodicWork(NAME, ExistingPeriodicWorkPolicy.KEEP, request)
        }
    }
}
