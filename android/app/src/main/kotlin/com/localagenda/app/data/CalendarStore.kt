package com.localagenda.app.data

import android.content.SharedPreferences
import android.util.Log
import com.localagenda.app.logic.ViewMode
import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject

/**
 * A calendar the user added: the SAF [tree] they picked (the persisted grant is on it) and the
 * document [root] that is the calendar folder (the tree's own root, or a folder inside it for a
 * calendar made in a picked folder). [name] and [color] are the last ones seen, so the side panel
 * can still show a calendar whose folder cannot be read right now.
 */
data class CalendarRef(val tree: String, val root: String, val name: String, val color: String?) {
    val key: String get() = "$tree|$root"
}

/** Everything the app remembers between runs: the calendars, the selected one, the view, the look. */
class CalendarStore(private val prefs: SharedPreferences) {

    fun calendars(): List<CalendarRef> {
        val text = prefs.getString(KEY_CALENDARS, null) ?: return emptyList()
        return try {
            val array = JSONArray(text)
            (0 until array.length()).map { i ->
                val o = array.getJSONObject(i)
                CalendarRef(o.getString("tree"), o.getString("root"), o.optString("name", ""), o.optString("color", "").ifEmpty { null })
            }
        } catch (e: JSONException) {
            Log.e(TAG, "the calendar list is unreadable, starting empty", e)
            emptyList()
        }
    }

    fun saveCalendars(list: List<CalendarRef>) {
        val array = JSONArray()
        for (c in list) {
            array.put(JSONObject().put("tree", c.tree).put("root", c.root).put("name", c.name).put("color", c.color ?: ""))
        }
        prefs.edit().putString(KEY_CALENDARS, array.toString()).apply()
    }

    /** The key of the selected calendar, or [ALL]; `null` before the first choice. */
    var selected: String?
        get() = prefs.getString(KEY_SELECTED, null)
        set(value) = prefs.edit().putString(KEY_SELECTED, value).apply()

    var mode: ViewMode
        get() = prefs.getString(KEY_MODE, null)?.let { name -> ViewMode.entries.firstOrNull { it.name == name } } ?: ViewMode.AGENDA
        set(value) = prefs.edit().putString(KEY_MODE, value.name).apply()

    /** `system`, `light` or `dark`. */
    var theme: String
        get() = prefs.getString(KEY_THEME, "system") ?: "system"
        set(value) = prefs.edit().putString(KEY_THEME, value).apply()

    /** The copy in the system calendar (off until the user turns it on and grants calendar access). */
    var mirrorOn: Boolean
        get() = prefs.getBoolean(KEY_MIRROR, false)
        set(value) = prefs.edit().putBoolean(KEY_MIRROR, value).apply()

    /** Keys of the calendars the user left out of the system-calendar copy. */
    var mirrorSkipped: Set<String>
        get() = prefs.getStringSet(KEY_MIRROR_SKIP, null)?.toSet() ?: emptySet()
        set(value) = prefs.edit().putStringSet(KEY_MIRROR_SKIP, value.toSet()).apply()

    companion object {
        const val ALL = "*"
        private const val TAG = "CalendarStore"
        private const val KEY_CALENDARS = "calendars"
        private const val KEY_SELECTED = "selected"
        private const val KEY_MODE = "mode"
        private const val KEY_THEME = "theme"
        private const val KEY_MIRROR = "mirror"
        private const val KEY_MIRROR_SKIP = "mirror_skip"
    }
}
