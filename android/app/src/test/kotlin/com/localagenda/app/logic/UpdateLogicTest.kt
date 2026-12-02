package com.localagenda.app.logic

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class UpdateLogicTest {
    private val base = RELEASE_DOWNLOAD_PREFIX + "v0.3.0/"

    private fun json(tag: String = "v0.3.0", apk: String = "localagenda-android-0.3.0.apk", extra: String = "") = """
        {"tag_name":"$tag","draft":false,"prerelease":false,"assets":[
          {"name":"$apk","size":1234,"browser_download_url":"${base}$apk"},
          {"name":"SHA256SUMS.txt","size":99,"browser_download_url":"${base}SHA256SUMS.txt"}$extra]}
    """.trimIndent()

    @Test fun versionsCompareNumerically() {
        assertTrue(isNewerVersion("0.10.0", "0.9.9"))
        assertTrue(isNewerVersion("v1.0.0", "0.99.99"))
        assertFalse(isNewerVersion("0.2.0", "0.2.0"))
        assertFalse(isNewerVersion("0.1.9", "0.2.0"))
        assertFalse(isNewerVersion("banana", "0.2.0"))
    }

    @Test fun versionCodeGrowsWithTheVersion() {
        assertEquals(200, versionCodeFor("0.2.0"))
        assertEquals(10203, versionCodeFor("1.2.3"))
        assertTrue(versionCodeFor("0.10.0")!! > versionCodeFor("0.9.9")!!)
        assertNull(versionCodeFor("1.2"))
    }

    @Test fun picksTheApkAndTheSums() {
        val o = pickOffer(json(), "0.2.0")!!
        assertEquals("0.3.0", o.version)
        assertEquals(base + "localagenda-android-0.3.0.apk", o.apkUrl)
        assertEquals(base + "SHA256SUMS.txt", o.sumsUrl)
        assertEquals(1234L, o.apkSize)
    }

    @Test fun nothingNewerNothingOffered() = assertNull(pickOffer(json(), "0.3.0"))

    @Test fun aReleaseWithoutTheAndroidApkIsIgnored() = assertNull(pickOffer(json(apk = "other.apk"), "0.2.0"))

    @Test fun draftsAndPrereleasesAreIgnored() {
        assertNull(pickOffer(json().replace("\"prerelease\":false", "\"prerelease\":true"), "0.2.0"))
        assertNull(pickOffer("not json", "0.2.0"))
    }

    @Test fun onlyThisRepositoryIsAllowed() {
        assertTrue(isAllowedDownload(base + "x.apk"))
        assertFalse(isAllowedDownload("https://github.com/Evil/Local-Agenda/releases/download/v1/x.apk"))
        assertFalse(isAllowedDownload("http://github.com/Styx-Studios/Local-Agenda/releases/download/v1/x.apk"))
        val evil = json().replace(RELEASE_DOWNLOAD_PREFIX + "v0.3.0/localagenda-android-0.3.0.apk", "https://evil.example/a.apk")
        assertNull(pickOffer(evil, "0.2.0"))
    }

    @Test fun checksumIsFoundByFileName() {
        val h = "a".repeat(64)
        val sums = "${"b".repeat(64)}  other.zip\n$h  localagenda-android-0.3.0.apk\n"
        assertEquals(h, checksumFor(sums, "localagenda-android-0.3.0.apk"))
        assertNull(checksumFor(sums, "missing.apk"))
        assertNull(checksumFor("garbage", "x"))
    }
}
