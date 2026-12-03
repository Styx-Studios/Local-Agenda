package com.localagenda.app.work

import android.content.Context
import android.util.Log
import com.localagenda.app.CalendarSource
import com.localagenda.app.data.CalendarStore
import com.localagenda.app.describe
import com.localagenda.app.logic.refreshSubscription
import kotlinx.coroutines.CancellationException

/**
 * Refreshes the subscribed calendars: the due ones (from [RefreshWorker]), or the ones asked for right now. Each one
 * opens its own handle on the folder, so a slow server never holds the app's calendar lock. Blocking: call off the
 * main thread.
 */
object Subscriptions {
    private const val TAG = "Subscriptions"

    /** Refresh the subscriptions among [only] (all when `null`); [force] ignores the interval. Returns the failures. */
    fun refresh(context: Context, force: Boolean = false, only: Set<String>? = null): List<String> {
        val failures = ArrayList<String>()
        val refs = CalendarStore(context.getSharedPreferences("agenda", Context.MODE_PRIVATE)).calendars()
        for (ref in refs) {
            if (only != null && ref.key !in only) continue
            if (!CalendarSource.hasGrant(context, ref.tree)) continue
            try {
                val cal = CalendarSource.open(context, ref)
                val url = cal.info().subscriptionUrl ?: continue
                val now = System.currentTimeMillis() / 1000
                if (!force && !cal.refreshDue(now)) continue
                refreshSubscription(
                    url,
                    fetch = SubscriptionNet::fetch,
                    apply = { cal.applySubscription(it, now) },
                    failed = { why -> cal.subscriptionFailed(why, now) },
                )?.let { failures += "${ref.name}: $it" }
            } catch (e: Exception) {
                if (e is CancellationException) throw e
                Log.e(TAG, "cannot refresh ${ref.name}", e)
                failures += "${ref.name}: ${describe(e)}"
            }
        }
        return failures
    }
}
