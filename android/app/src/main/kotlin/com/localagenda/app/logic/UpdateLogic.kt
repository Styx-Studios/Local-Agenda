package com.localagenda.app.logic

import org.json.JSONException
import org.json.JSONObject

/** The newest release found: its [version], the APK to download and the checksum list that vouches for it. */
data class UpdateOffer(val version: String, val apkUrl: String, val apkSize: Long, val sumsUrl: String)

/** Only releases of this repository are ever downloaded. */
const val RELEASE_DOWNLOAD_PREFIX = "https://github.com/Styx-Studios/Local-Agenda/releases/download/"
const val LATEST_RELEASE_API = "https://api.github.com/repos/Styx-Studios/Local-Agenda/releases/latest"
const val SUMS_ASSET = "SHA256SUMS.txt"

/** `0.2.1` (an optional leading `v` is allowed) to its numbers; null for anything else. */
fun parseVersion(s: String): List<Int>? {
    val parts = s.trim().removePrefix("v").split('.')
    if (parts.size != 3) return null
    val nums = parts.map { it.toIntOrNull()?.takeIf { n -> n >= 0 } ?: return null }
    return nums
}

/** Is [remote] strictly newer than [local]? Unreadable versions are never newer. */
fun isNewerVersion(remote: String, local: String): Boolean {
    val r = parseVersion(remote) ?: return false
    val l = parseVersion(local) ?: return false
    for (i in 0 until 3) if (r[i] != l[i]) return r[i] > l[i]
    return false
}

/** The Android versionCode for a versionName (`X*10000 + Y*100 + Z`); the Gradle build uses the same formula. */
fun versionCodeFor(name: String): Int? = parseVersion(name)?.let { it[0] * 10000 + it[1] * 100 + it[2] }

/** Is [url] a download from this repository's releases? */
fun isAllowedDownload(url: String): Boolean = url.startsWith(RELEASE_DOWNLOAD_PREFIX) && !url.contains("..")

/**
 * The offer in a `releases/latest` answer, when it is newer than [current]: the `localagenda-android-X.Y.Z.apk`
 * asset and the `SHA256SUMS.txt` of the same release. Null when there is nothing newer, the release lacks either
 * asset, or the JSON is not what we expect.
 */
fun pickOffer(json: String, current: String): UpdateOffer? {
    try {
        val root = JSONObject(json)
        if (root.optBoolean("draft") || root.optBoolean("prerelease")) return null
        val version = root.optString("tag_name").removePrefix("v")
        if (!isNewerVersion(version, current)) return null
        val assets = root.optJSONArray("assets") ?: return null
        var apk: JSONObject? = null
        var sums: String? = null
        for (i in 0 until assets.length()) {
            val a = assets.optJSONObject(i) ?: continue
            val name = a.optString("name")
            val url = a.optString("browser_download_url")
            if (name == "localagenda-android-$version.apk") apk = a
            if (name == SUMS_ASSET) sums = url
        }
        val apkUrl = apk?.optString("browser_download_url").orEmpty()
        if (apk == null || sums == null || !isAllowedDownload(apkUrl) || !isAllowedDownload(sums)) return null
        return UpdateOffer(version, apkUrl, apk.optLong("size", -1), sums)
    } catch (_: JSONException) {
        return null
    }
}

/** The SHA-256 (lowercase hex) listed for [fileName] in a `sha256sum` file; null when absent or malformed. */
fun checksumFor(sums: String, fileName: String): String? {
    for (line in sums.lineSequence()) {
        val m = Regex("^([0-9a-fA-F]{64})[ *]+(.+)$").find(line.trim()) ?: continue
        if (m.groupValues[2].trim() == fileName) return m.groupValues[1].lowercase()
    }
    return null
}
