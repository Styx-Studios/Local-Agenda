package com.localagenda.app.mirror

import android.accounts.Account
import android.app.Service
import android.content.AbstractThreadedSyncAdapter
import android.content.ContentProviderClient
import android.content.Context
import android.content.Intent
import android.content.SyncResult
import android.os.Bundle
import android.os.IBinder
import android.util.Log
import com.localagenda.app.alarm.Scheduler

/**
 * The calendar sync adapter of the mirror account. Calendar apps (Google Calendar among them) only
 * open the events of accounts that have one; it talks to no server. When the system or a calendar
 * app asks for a sync ("refresh"), it reads the folders again, which brings the copy up to date.
 */
class MirrorSyncAdapter(context: Context) : AbstractThreadedSyncAdapter(context, true, false) {
    override fun onPerformSync(account: Account?, extras: Bundle?, authority: String?, provider: ContentProviderClient?, syncResult: SyncResult?) {
        try {
            Scheduler.recomputeFromCalendars(context)
        } catch (e: Exception) {
            Log.e("SystemMirror", "sync request failed", e)
        }
    }
}

/** Hands [MirrorSyncAdapter] to the sync manager. */
class MirrorSyncService : Service() {
    private val adapter by lazy { MirrorSyncAdapter(applicationContext) }

    override fun onBind(intent: Intent?): IBinder = adapter.syncAdapterBinder
}
