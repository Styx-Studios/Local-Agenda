package com.localagenda.app.work

import android.content.Context
import android.util.Log
import androidx.work.CoroutineWorker
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import com.localagenda.app.CalendarSource
import com.localagenda.app.data.CalendarStore
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * Every 15 minutes: read each calendar folder so the parse index is warm and a broken folder or
 * a lost permission shows up early. It changes nothing in the folders. (Reminders are a later step.)
 */
class RefreshWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork(): Result = withContext(Dispatchers.IO) {
        val store = CalendarStore(applicationContext.getSharedPreferences("agenda", Context.MODE_PRIVATE))
        for (ref in store.calendars()) {
            if (!CalendarSource.hasGrant(applicationContext, ref.tree)) {
                Log.w(TAG, "no permission for ${ref.name}")
                continue
            }
            try {
                CalendarSource.open(applicationContext, ref).load()
            } catch (e: Exception) {
                // One broken calendar must not stop the others; the app shows the reason when opened.
                Log.e(TAG, "cannot refresh ${ref.name}", e)
            }
        }
        Result.success()
    }

    companion object {
        private const val TAG = "RefreshWorker"
        private const val NAME = "refresh-calendars"

        fun schedule(context: Context) {
            val request = PeriodicWorkRequestBuilder<RefreshWorker>(15, TimeUnit.MINUTES).build()
            WorkManager.getInstance(context).enqueueUniquePeriodicWork(NAME, ExistingPeriodicWorkPolicy.KEEP, request)
        }
    }
}
