package com.localagenda.app.mirror

import android.Manifest
import android.accounts.Account
import android.accounts.AccountManager
import android.content.ContentProviderOperation
import android.content.ContentUris
import android.content.ContentResolver
import android.content.ContentValues
import android.content.Context
import android.content.pm.PackageManager
import android.net.Uri
import android.provider.CalendarContract
import android.provider.CalendarContract.Calendars
import android.provider.CalendarContract.Events
import android.util.Log
import com.localagenda.app.R
import com.localagenda.app.logic.MirrorCalendar
import com.localagenda.app.logic.MirrorEvent
import com.localagenda.app.logic.Stored
import com.localagenda.app.logic.planCalendars
import com.localagenda.app.logic.planEvents

/**
 * One calendar to mirror. [events] `null` means the folder could not be read this time: its system
 * calendar stays as it was instead of being emptied.
 */
class MirrorSource(val calendar: MirrorCalendar, val events: List<MirrorEvent>?)

/**
 * The one-way copy of Local Agenda's calendars in the system calendar (`CalendarContract`), so the
 * widget, the watch, Android Auto and other calendar apps show the events.
 *
 * Everything lives under the app's own account (a no-network account type, see [MirrorAuthenticator]):
 * one read-only system calendar per Local Agenda calendar, no reminders (the app's own alarms stay
 * the only ones). Writes go in as the account's sync adapter, the only writer the provider allows on
 * a read-only calendar. Removing the account — here or when the app is uninstalled — makes the
 * provider drop every calendar and event of it.
 */
object SystemMirror {
    private const val TAG = "SystemMirror"
    private const val BATCH = 200
    private val lock = Any()

    fun hasPermission(context: Context): Boolean =
        context.checkSelfPermission(Manifest.permission.READ_CALENDAR) == PackageManager.PERMISSION_GRANTED &&
            context.checkSelfPermission(Manifest.permission.WRITE_CALENDAR) == PackageManager.PERMISSION_GRANTED

    /** The account everything is filed under; its type is the application id (debug and release differ). */
    fun account(context: Context): Account = Account(context.getString(R.string.app_name_account), context.getString(R.string.mirror_account_type))

    /**
     * Make the provider hold exactly [sources]: calendars that are not there any more are removed,
     * names and colors follow, and each readable calendar gets its events inserted, updated or
     * deleted as the diff says. Rows that are already right are not touched. Throws
     * [SecurityException] without the calendar permission.
     */
    fun sync(context: Context, sources: List<MirrorSource>, zone: String) = synchronized(lock) {
        val account = ensureAccount(context)
        val resolver = context.contentResolver
        val calendars = readCalendars(resolver, account)
        val calPlan = planCalendars(calendars, sources.map { it.calendar })
        val ops = ArrayList<ContentProviderOperation>()
        for (id in calPlan.deletes) ops += ContentProviderOperation.newDelete(asSyncAdapter(Calendars.CONTENT_URI, account).withId(id)).build()
        for (u in calPlan.updates) {
            ops += ContentProviderOperation.newUpdate(asSyncAdapter(Calendars.CONTENT_URI, account).withId(u.id)).withValues(calendarValues(u.row, account, zone)).build()
        }
        for (c in calPlan.inserts) ops += ContentProviderOperation.newInsert(asSyncAdapter(Calendars.CONTENT_URI, account)).withValues(calendarValues(c, account, zone)).build()
        apply(resolver, ops)
        val ids = readCalendars(resolver, account).associate { it.row.key to it.id }
        for (source in sources) {
            val events = source.events ?: continue
            val calId = ids[source.calendar.key] ?: continue
            val plan = planEvents(readEvents(resolver, account, calId), events)
            if (plan.isEmpty) continue
            Log.i(TAG, "${source.calendar.name}: +${plan.inserts.size} ~${plan.updates.size} -${plan.deletes.size}")
            val evOps = ArrayList<ContentProviderOperation>()
            for (id in plan.deletes) evOps += ContentProviderOperation.newDelete(asSyncAdapter(Events.CONTENT_URI, account).withId(id)).build()
            for (u in plan.updates) evOps += ContentProviderOperation.newUpdate(asSyncAdapter(Events.CONTENT_URI, account).withId(u.id)).withValues(eventValues(u.row, calId)).build()
            for (e in plan.inserts) evOps += ContentProviderOperation.newInsert(asSyncAdapter(Events.CONTENT_URI, account)).withValues(eventValues(e, calId)).build()
            apply(resolver, evOps)
        }
    }

    /** Remove every calendar and event the mirror made, and the account itself. */
    fun clear(context: Context) = synchronized(lock) {
        val account = account(context)
        if (hasPermission(context)) {
            val deleted = context.contentResolver.delete(
                asSyncAdapter(Calendars.CONTENT_URI, account),
                "${Calendars.ACCOUNT_NAME} = ? AND ${Calendars.ACCOUNT_TYPE} = ?",
                arrayOf(account.name, account.type),
            )
            Log.i(TAG, "removed $deleted system calendars")
        }
        // Without the permission the account removal still makes the provider drop the rows.
        AccountManager.get(context).removeAccountExplicitly(account)
    }

    /** The system calendars the mirror made, by the Local Agenda key they stand for. */
    fun readCalendars(resolver: ContentResolver, account: Account): List<Stored<MirrorCalendar>> {
        val projection = arrayOf(Calendars._ID, Calendars._SYNC_ID, Calendars.CALENDAR_DISPLAY_NAME, Calendars.CALENDAR_COLOR)
        val out = ArrayList<Stored<MirrorCalendar>>()
        resolver.query(
            Calendars.CONTENT_URI, projection,
            "${Calendars.ACCOUNT_NAME} = ? AND ${Calendars.ACCOUNT_TYPE} = ?", arrayOf(account.name, account.type), null,
        )?.use { c ->
            while (c.moveToNext()) {
                out += Stored(c.getLong(0), MirrorCalendar(c.getString(1).orEmpty(), c.getString(2).orEmpty(), c.getInt(3)))
            }
        }
        return out
    }

    /** The events of one mirrored calendar (deleted rows the provider still keeps are left out). */
    fun readEvents(resolver: ContentResolver, account: Account, calendarId: Long): List<Stored<MirrorEvent>> {
        val projection = arrayOf(
            Events._ID, Events._SYNC_ID, Events.TITLE, Events.DTSTART, Events.DTEND, Events.ALL_DAY,
            Events.EVENT_TIMEZONE, Events.EVENT_LOCATION, Events.DESCRIPTION,
        )
        val out = ArrayList<Stored<MirrorEvent>>()
        resolver.query(
            asSyncAdapter(Events.CONTENT_URI, account), projection,
            "${Events.CALENDAR_ID} = ? AND ${Events.DELETED} = 0", arrayOf(calendarId.toString()), null,
        )?.use { c ->
            while (c.moveToNext()) {
                out += Stored(
                    c.getLong(0),
                    MirrorEvent(
                        syncId = c.getString(1).orEmpty(),
                        title = c.getString(2).orEmpty(),
                        startMs = c.getLong(3),
                        endMs = c.getLong(4),
                        allDay = c.getInt(5) != 0,
                        timeZone = c.getString(6).orEmpty(),
                        location = c.getString(7)?.takeIf { it.isNotBlank() },
                        notes = c.getString(8)?.takeIf { it.isNotBlank() },
                    ),
                )
            }
        }
        return out
    }

    private fun ensureAccount(context: Context): Account {
        val account = account(context)
        val manager = AccountManager.get(context)
        if (manager.getAccountsByType(account.type).none { it.name == account.name }) {
            // false when it is already there (a race with another sync): either way it exists now.
            manager.addAccountExplicitly(account, null, null)
        }
        return account
    }

    private fun calendarValues(c: MirrorCalendar, account: Account, zone: String) = ContentValues().apply {
        put(Calendars.ACCOUNT_NAME, account.name)
        put(Calendars.ACCOUNT_TYPE, account.type)
        put(Calendars._SYNC_ID, c.key)
        put(Calendars.NAME, c.key)
        put(Calendars.CALENDAR_DISPLAY_NAME, c.name)
        put(Calendars.CALENDAR_COLOR, c.color)
        put(Calendars.CALENDAR_ACCESS_LEVEL, Calendars.CAL_ACCESS_READ)
        put(Calendars.OWNER_ACCOUNT, account.name)
        put(Calendars.VISIBLE, 1)
        put(Calendars.SYNC_EVENTS, 1)
        put(Calendars.CALENDAR_TIME_ZONE, zone)
        // No reminders on this copy: Local Agenda's own alarms are the only ones.
        put(Calendars.MAX_REMINDERS, 0)
        put(Calendars.CAN_MODIFY_TIME_ZONE, 0)
        put(Calendars.CAN_ORGANIZER_RESPOND, 0)
    }

    private fun eventValues(e: MirrorEvent, calendarId: Long) = ContentValues().apply {
        put(Events.CALENDAR_ID, calendarId)
        put(Events._SYNC_ID, e.syncId)
        put(Events.TITLE, e.title)
        put(Events.DTSTART, e.startMs)
        put(Events.DTEND, e.endMs)
        put(Events.ALL_DAY, if (e.allDay) 1 else 0)
        put(Events.EVENT_TIMEZONE, e.timeZone)
        put(Events.EVENT_LOCATION, e.location)
        put(Events.DESCRIPTION, e.notes)
        put(Events.HAS_ALARM, 0)
        put(Events.STATUS, Events.STATUS_CONFIRMED)
        put(Events.GUESTS_CAN_MODIFY, 0)
        put(Events.DIRTY, 0)
    }

    private fun apply(resolver: ContentResolver, ops: List<ContentProviderOperation>) {
        for (chunk in ops.chunked(BATCH)) resolver.applyBatch(CalendarContract.AUTHORITY, ArrayList(chunk))
    }

    private fun asSyncAdapter(uri: Uri, account: Account): Uri = uri.buildUpon()
        .appendQueryParameter(CalendarContract.CALLER_IS_SYNCADAPTER, "true")
        .appendQueryParameter(Calendars.ACCOUNT_NAME, account.name)
        .appendQueryParameter(Calendars.ACCOUNT_TYPE, account.type)
        .build()

    /** The row [id] under this uri; the builder keeps the sync-adapter query. */
    private fun Uri.withId(id: Long): Uri = ContentUris.withAppendedId(this, id)
}
