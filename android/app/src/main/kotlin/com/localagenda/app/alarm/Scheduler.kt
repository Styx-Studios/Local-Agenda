package com.localagenda.app.alarm

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import android.util.Log
import com.localagenda.app.CalendarSource
import com.localagenda.app.MainActivity
import com.localagenda.app.R
import com.localagenda.app.data.CalendarStore
import com.localagenda.app.deviceZone
import com.localagenda.app.logic.Alarm
import com.localagenda.app.logic.AlarmKind
import com.localagenda.app.logic.LateFire
import com.localagenda.app.logic.MINUTE_MS
import com.localagenda.app.logic.ReminderSource
import com.localagenda.app.logic.isLate
import com.localagenda.app.logic.mergeSchedule
import com.localagenda.app.logic.planReminders
import com.localagenda.app.logic.snoozed
import com.localagenda.app.logic.taskSources
import com.localagenda.app.ffi.ItemRec
import com.localagenda.app.mirror.OpenedCalendar
import com.localagenda.app.mirror.mirrorAfterRead
import com.localagenda.app.logic.splitDue
import java.util.UUID

/**
 * Keeps the stored schedule and the one system alarm that points at its earliest entry. One alarm
 * at a time (a chain): when it fires, [tick] shows what is due and arms the next. Every path that
 * can break the chain (boot, time or zone change, app update, the 15-minute worker, opening the
 * app) calls [tick] or [update], so the chain is mended soon after.
 */
object Scheduler {
    private const val TAG = "Scheduler"
    const val ACTION_FIRE = "com.localagenda.app.alarm.FIRE"

    /** The plan from the calendars replaces the stored reminders; fires what was missed meanwhile. */
    fun update(context: Context, fresh: List<Alarm>) {
        val store = ReminderStore(context)
        val now = System.currentTimeMillis()
        store.update { stored -> mergeSchedule(fresh, stored, now) to Unit }
        tick(context)
    }

    /** Read every calendar folder (the 15-minute worker, a zone change) and re-plan. */
    fun recomputeFromCalendars(context: Context) {
        val store = ReminderStore(context)
        val calStore = CalendarStore(context.getSharedPreferences("agenda", Context.MODE_PRIVATE))
        val ring = store.ringCalendars()
        val zone = deviceZone().id
        val now = System.currentTimeMillis()
        val sources = ArrayList<ReminderSource>()
        val widgetCals = ArrayList<com.localagenda.app.widget.WidgetCal>()
        val opened = HashMap<String, OpenedCalendar>()
        for (ref in calStore.calendars()) {
            if (!CalendarSource.hasGrant(context, ref.tree)) continue
            try {
                val cal = CalendarSource.open(context, ref)
                val items = cal.load().items
                opened[ref.key] = OpenedCalendar(cal, items)
                widgetCals += com.localagenda.app.widget.WidgetCal(ref.key, ref.color ?: com.localagenda.app.logic.fallbackColor(ref.key), cal)
                sources += collectSources(cal, items, ref.key, ref.name, ref.key in ring, zone, now)
                sources += taskSources(items.mapNotNull { (it as? ItemRec.Task)?.task }, ref.key, ref.name, ref.key in ring, deviceZone())
            } catch (e: Exception) {
                // One broken calendar must not stop the reminders of the others.
                Log.e(TAG, "cannot plan ${ref.name}", e)
            }
        }
        update(context, planReminders(sources, now))
        com.localagenda.app.widget.NextUpdater.refresh(context, widgetCals, calStore.selected)
        mirrorAfterRead(context, calStore, calStore.calendars(), opened, zone, now)
    }

    /** Fire what is due, drop what is too old, arm the next one. Safe to call at any time. */
    fun tick(context: Context) {
        val store = ReminderStore(context)
        val now = System.currentTimeMillis()
        val due = store.update { stored ->
            val split = splitDue(stored, now)
            split.rest to split.fire
        }
        for (alarm in due) {
            if (isLate(alarm.at, now)) store.addLate(LateFire(alarm.title, alarm.at, now))
            Notifier.fire(context, alarm)
        }
        arm(context, store.schedule())
    }

    private fun arm(context: Context, schedule: List<Alarm>) {
        val am = context.getSystemService(AlarmManager::class.java)
        val pi = firePending(context)
        am.cancel(pi)
        val next = schedule.minByOrNull { it.at } ?: return
        try {
            if (next.ring) {
                val show = PendingIntent.getActivity(context, 0, Intent(context, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
                am.setAlarmClock(AlarmManager.AlarmClockInfo(next.at, show), pi)
            } else if (Build.VERSION.SDK_INT < 31 || am.canScheduleExactAlarms()) {
                am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, next.at, pi)
            } else {
                // No exact-alarm access: the system may delay it a few minutes; the health screen says so.
                am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, next.at, pi)
            }
        } catch (e: SecurityException) {
            Log.e(TAG, "the system refused the exact alarm, using an inexact one", e)
            am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, next.at, pi)
        }
    }

    private fun firePending(context: Context): PendingIntent =
        PendingIntent.getBroadcast(
            context, 1,
            Intent(context, AlarmReceiver::class.java).setAction(ACTION_FIRE),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )

    /** Fire [alarm] again in 10 minutes. */
    fun snooze(context: Context, alarm: Alarm) {
        val now = System.currentTimeMillis()
        ReminderStore(context).update { stored -> (stored + snoozed(alarm, now)) to Unit }
        tick(context)
    }

    /** A test from the health screen: a reminder or an alarm in one minute. */
    fun scheduleTest(context: Context, ring: Boolean) {
        val at = System.currentTimeMillis() + MINUTE_MS
        val alarm = Alarm(
            "test|${UUID.randomUUID()}", at, context.getString(if (ring) R.string.test_alarm_title else R.string.test_reminder_title),
            "", "", "", at, false, ring, AlarmKind.TEST,
        )
        ReminderStore(context).update { stored -> (stored + alarm) to Unit }
        tick(context)
    }
}
