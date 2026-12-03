package com.localagenda.app

import android.Manifest
import android.accounts.AccountManager
import android.content.ContentUris
import android.content.Context
import android.provider.CalendarContract
import android.provider.CalendarContract.Calendars
import android.provider.CalendarContract.Events
import android.provider.CalendarContract.Instances
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.localagenda.app.data.CalendarRef
import com.localagenda.app.data.CalendarStore
import com.localagenda.app.ffi.AgendaCalendar
import com.localagenda.app.ffi.EventRec
import com.localagenda.app.mirror.OpenedCalendar
import com.localagenda.app.mirror.SystemMirror
import com.localagenda.app.mirror.mirrorAfterRead
import java.time.LocalDate
import java.time.ZoneId
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The copy in the system calendar against the real calendar provider of the emulator, through the
 * same entry point the app and the periodic worker call ([mirrorAfterRead]) and the real Rust core:
 * turning it on creates the calendars and events, an edit follows, turning it off removes it all.
 */
@RunWith(AndroidJUnit4::class)
class SystemMirrorTest {
    private val context: Context = InstrumentationRegistry.getInstrumentation().targetContext
    private val resolver get() = context.contentResolver
    private val zone = "America/Sao_Paulo"
    private val store = CalendarStore(context.getSharedPreferences("mirror-test", Context.MODE_PRIVATE))
    private val workRef = CalendarRef("tree:test", "work", "Work", "#336699")
    private val homeRef = CalendarRef("tree:test", "home", "Home", "#0B8F6B")
    private val tomorrow = LocalDate.now(ZoneId.of(zone)).plusDays(1)

    private fun event(title: String, start: String, end: String?) = EventRec(
        uid = "", file = null, title = title, start = start, end = end, location = null, notes = null,
        recurrence = null, exdates = emptyList(), reminders = emptyList(), cancelled = false,
        origin = null, sequence = 0u, lastModified = null,
    )

    private fun at(day: LocalDate, hm: String) = "${day}T$hm:00[$zone]"

    @Before
    fun setUp() {
        val auto = InstrumentationRegistry.getInstrumentation().uiAutomation
        auto.grantRuntimePermission(context.packageName, Manifest.permission.READ_CALENDAR)
        auto.grantRuntimePermission(context.packageName, Manifest.permission.WRITE_CALENDAR)
        SystemMirror.clear(context)
        store.mirrorSkipped = emptySet()
        store.mirrorOn = true
    }

    @After
    fun tearDown() {
        SystemMirror.clear(context)
        context.getSharedPreferences("mirror-test", Context.MODE_PRIVATE).edit().clear().commit()
    }

    private fun sync(opened: Map<String, OpenedCalendar>) =
        mirrorAfterRead(context, store, listOf(workRef, homeRef), opened, zone, System.currentTimeMillis())

    private fun open(vararg cals: Pair<CalendarRef, AgendaCalendar>) = cals.associate { (ref, cal) -> ref.key to OpenedCalendar(cal, cal.load().items) }

    private fun calendars(): Map<String, Pair<Long, Pair<String, Int>>> {
        val account = SystemMirror.account(context)
        return SystemMirror.readCalendars(resolver, account).associate { it.row.key to (it.id to (it.row.name to it.row.color)) }
    }

    private fun titles(calendarId: Long): List<String> =
        SystemMirror.readEvents(resolver, SystemMirror.account(context), calendarId).map { it.row.title }.sorted()

    @Test
    fun onEditOff() {
        val work = AgendaCalendar.create(InMemoryDir(), "tree/Work", "Work", "#336699", null)
        val home = AgendaCalendar.create(InMemoryDir(), "tree/Home", "Home", "#0B8F6B", null)
        val dentist = work.saveEvent(event("Dentist", at(tomorrow, "10:00"), at(tomorrow, "11:00")).copy(reminders = listOf(30)))
        work.saveEvent(event("Standup", at(tomorrow, "09:00"), at(tomorrow, "09:15")).copy(recurrence = "FREQ=WEEKLY;COUNT=4", reminders = listOf(5)))
        work.saveEvent(event("Holiday", tomorrow.toString(), tomorrow.plusDays(1).toString()))
        val dinner = home.saveEvent(event("Dinner", at(tomorrow, "20:00"), at(tomorrow, "22:00")))

        // On: one read-only system calendar per Local Agenda calendar, with name and color.
        sync(open(workRef to work, homeRef to home))
        val cals = calendars()
        assertEquals(setOf(workRef.key, homeRef.key), cals.keys)
        val workId = cals.getValue(workRef.key).first
        val homeId = cals.getValue(homeRef.key).first
        assertEquals("Work" to 0xFF336699.toInt(), cals.getValue(workRef.key).second)
        assertEquals("Home" to 0xFF0B8F6B.toInt(), cals.getValue(homeRef.key).second)
        resolver.query(ContentUris.withAppendedId(Calendars.CONTENT_URI, workId), arrayOf(Calendars.CALENDAR_ACCESS_LEVEL), null, null, null)?.use {
            assertTrue(it.moveToFirst())
            assertEquals(Calendars.CAL_ACCESS_READ, it.getInt(0))
        }
        // The series goes in as its four occurrences; the all-day event as one.
        assertEquals(listOf("Dentist", "Holiday", "Standup", "Standup", "Standup", "Standup"), titles(workId))
        assertEquals(listOf("Dinner"), titles(homeId))
        // No reminders are copied: the app's own alarms stay the only ones.
        val ids = SystemMirror.readEvents(resolver, SystemMirror.account(context), workId).map { it.id }
        resolver.query(CalendarContract.Reminders.CONTENT_URI, arrayOf(CalendarContract.Reminders._ID), "${CalendarContract.Reminders.EVENT_ID} IN (${ids.joinToString(",")})", null, null)
            .use { assertEquals(0, it?.count ?: 0) }
        // What other calendar apps read: the provider's instances of tomorrow.
        val dayStart = tomorrow.atStartOfDay(ZoneId.of(zone)).toInstant().toEpochMilli()
        val instances = Instances.CONTENT_URI.buildUpon().also { ContentUris.appendId(it, dayStart); ContentUris.appendId(it, dayStart + 86_400_000) }.build()
        val seen = ArrayList<String>()
        resolver.query(instances, arrayOf(Instances.TITLE), "${Instances.CALENDAR_ID} IN (?, ?)", arrayOf(workId.toString(), homeId.toString()), null)?.use {
            while (it.moveToNext()) seen += it.getString(0)
        }
        assertEquals(listOf("Dentist", "Dinner", "Holiday", "Standup"), seen.sorted())

        // A second sync with nothing changed keeps every row as it is.
        val before = SystemMirror.readEvents(resolver, SystemMirror.account(context), workId).map { it.id }.sorted()
        sync(open(workRef to work, homeRef to home))
        assertEquals(before, SystemMirror.readEvents(resolver, SystemMirror.account(context), workId).map { it.id }.sorted())

        // An edit follows: a renamed event, a deleted one, a renamed calendar.
        work.saveEvent(dentist.copy(title = "Dentist (moved)"))
        home.trash(dinner.file ?: error("saved event has a file"))
        work.setInfo("Job", "#336699")
        val job = workRef.copy(name = "Job")
        mirrorAfterRead(context, store, listOf(job, homeRef), open(workRef to work, homeRef to home), zone, System.currentTimeMillis())
        assertEquals("Job", calendars().getValue(workRef.key).second.first)
        assertTrue("Dentist (moved)" in titles(workId))
        assertFalse("Dentist" in titles(workId))
        assertEquals(emptyList<String>(), titles(homeId))

        // A calendar left out of the copy disappears from the system calendar.
        store.mirrorSkipped = setOf(homeRef.key)
        sync(open(workRef to work, homeRef to home))
        assertEquals(setOf(workRef.key), calendars().keys)

        // A folder that cannot be read keeps its last copy instead of being emptied.
        sync(emptyMap())
        assertEquals(6, titles(workId).size)

        // Off: the calendars, their events and the account are gone.
        SystemMirror.clear(context)
        assertEquals(emptyMap<String, Any>(), calendars())
        resolver.query(Events.CONTENT_URI, arrayOf(Events._ID), "${Events.CALENDAR_ID} = ?", arrayOf(workId.toString()), null).use { assertEquals(0, it?.count ?: 0) }
        assertFalse(AccountManager.get(context).getAccountsByType(SystemMirror.account(context).type).isNotEmpty())
    }

    @Test
    fun offInTheSettingsMeansNothingIsWritten() {
        store.mirrorOn = false
        val work = AgendaCalendar.create(InMemoryDir(), "tree/Work", "Work", null, null)
        work.saveEvent(event("Dentist", at(tomorrow, "10:00"), at(tomorrow, "11:00")))
        sync(open(workRef to work))
        assertEquals(emptyMap<String, Any>(), calendars())
    }
}
