package com.localagenda.app

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Startup smoke test: opens [MainActivity] on a real emulator and waits for the first screen.
 * It catches what neither the build nor the JVM tests can: a native library that fails to load
 * (JNA, a missing ABI), a wrong manifest, a crash before the first frame.
 */
@RunWith(AndroidJUnit4::class)
class SmokeTest {
    @get:Rule
    val rule = createAndroidComposeRule<MainActivity>()

    @Test
    fun appOpensOnTheFolderPicker() {
        // The first Compose hierarchy can take a while to appear on a CI emulator.
        rule.waitUntil(timeoutMillis = 120_000) {
            runCatching { rule.onAllNodesWithText("Choose a calendar folder").fetchSemanticsNodes().isNotEmpty() }.getOrDefault(false)
        }
        rule.onNodeWithText("Choose a calendar folder").assertIsDisplayed()
    }
}
