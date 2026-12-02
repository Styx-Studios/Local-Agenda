package com.localagenda.app.alarm

import android.content.Context
import android.util.Log
import com.localagenda.app.logic.Alarm
import com.localagenda.app.logic.LateFire
import com.localagenda.app.logic.decodeLate
import com.localagenda.app.logic.decodeSchedule
import com.localagenda.app.logic.encodeLate
import com.localagenda.app.logic.encodeSchedule
import java.io.File
import java.io.IOException

/**
 * The next alarms, the late-fire log and the per-calendar "ring" switches, in device-protected
 * storage: the system reads it before the first unlock, so a reboot can re-arm (and fire) without
 * opening a calendar folder. One lock for every reader and writer (receiver, worker, activity).
 */
class ReminderStore(context: Context) {
    private val dp: Context = if (android.os.Build.VERSION.SDK_INT >= 24) context.createDeviceProtectedStorageContext() else context
    private val scheduleFile = File(dp.filesDir, "schedule.json")
    private val lateFile = File(dp.filesDir, "late.json")
    private val prefs = dp.getSharedPreferences("alarms", Context.MODE_PRIVATE)

    fun schedule(): List<Alarm> = synchronized(LOCK) { read(scheduleFile)?.let(::decodeSchedule).orEmpty() }

    fun saveSchedule(list: List<Alarm>) = synchronized(LOCK) { write(scheduleFile, encodeSchedule(list)) }

    /** Read, change and write the schedule as one step. */
    fun <T> update(block: (List<Alarm>) -> Pair<List<Alarm>, T>): T = synchronized(LOCK) {
        val (next, result) = block(read(scheduleFile)?.let(::decodeSchedule).orEmpty())
        write(scheduleFile, encodeSchedule(next))
        result
    }

    fun lateFires(): List<LateFire> = synchronized(LOCK) { read(lateFile)?.let(::decodeLate).orEmpty() }

    fun addLate(entry: LateFire) = synchronized(LOCK) {
        write(lateFile, encodeLate((read(lateFile)?.let(::decodeLate).orEmpty() + entry)))
    }

    fun clearLate() = synchronized(LOCK) { write(lateFile, "[]") }

    /** Calendars (by key) whose reminders ring as an alarm instead of a plain notification. */
    fun ringCalendars(): Set<String> = prefs.getStringSet(KEY_RING, emptySet()).orEmpty().toSet()

    fun setRing(calendar: String, ring: Boolean) {
        val now = ringCalendars().toMutableSet()
        if (ring) now += calendar else now -= calendar
        prefs.edit().putStringSet(KEY_RING, now).apply()
    }

    private fun read(file: File): String? = try {
        if (file.exists()) file.readText() else null
    } catch (e: IOException) {
        Log.e(TAG, "cannot read ${file.name}", e)
        null
    }

    private fun write(file: File, text: String) {
        try {
            file.parentFile?.mkdirs()
            val tmp = File(file.path + ".tmp")
            tmp.writeText(text)
            if (!tmp.renameTo(file)) throw IOException("cannot replace ${file.name}")
        } catch (e: IOException) {
            Log.e(TAG, "cannot write ${file.name}", e)
        }
    }

    private companion object {
        const val TAG = "ReminderStore"
        const val KEY_RING = "ring_calendars"
        val LOCK = Any()
    }
}
