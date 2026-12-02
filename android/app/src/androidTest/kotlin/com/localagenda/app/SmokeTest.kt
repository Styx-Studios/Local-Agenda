package com.localagenda.app

import android.Manifest
import android.content.Context
import android.os.Build
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createEmptyComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Startup smoke test: opens [MainActivity] on a real emulator and waits for the first screen.
 * It catches what neither the build nor the JVM tests can: a native library that fails to load
 * (JNA, a missing ABI), a wrong manifest, a crash before the first frame.
 *
 * The app's saved calendars are cleared first, so the result does not depend on what an earlier
 * manual run left on the emulator.
 */
@RunWith(AndroidJUnit4::class)
class SmokeTest {
    @get:Rule
    val rule = createEmptyComposeRule()

    @Test
    fun appOpensOnTheFolderPicker() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        context.getSharedPreferences("agenda", Context.MODE_PRIVATE).edit().clear().commit()
        // The app asks for notifications on first open (API 33+); the system dialog would cover the screen.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            InstrumentationRegistry.getInstrumentation().uiAutomation
                .grantRuntimePermission(context.packageName, Manifest.permission.POST_NOTIFICATIONS)
        }
        ActivityScenario.launch(MainActivity::class.java).use {
            // The first Compose hierarchy can take a while to appear on a CI emulator.
            rule.waitUntil(timeoutMillis = 120_000) {
                runCatching { rule.onAllNodesWithText("Choose a calendar folder").fetchSemanticsNodes().isNotEmpty() }.getOrDefault(false)
            }
            rule.onNodeWithText("Choose a calendar folder").assertIsDisplayed()
        }
    }
}
