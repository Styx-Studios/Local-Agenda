package com.localagenda.app.logic

import android.content.pm.PackageInstaller
import org.junit.Assert.assertEquals
import org.junit.Test

class InstallOutcomeTest {
    @Test fun eachFailureStatusHasItsReason() {
        assertEquals(InstallRefusal.BLOCKED, InstallStatus.refusal(2))
        assertEquals(InstallRefusal.INVALID, InstallStatus.refusal(4))
        assertEquals(InstallRefusal.CONFLICT, InstallStatus.refusal(5))
        assertEquals(InstallRefusal.STORAGE, InstallStatus.refusal(6))
        assertEquals(InstallRefusal.INCOMPATIBLE, InstallStatus.refusal(7))
        assertEquals(InstallRefusal.TIMEOUT, InstallStatus.refusal(8))
    }

    @Test fun genericAndUnknownStatusesAreOther() {
        assertEquals(InstallRefusal.OTHER, InstallStatus.refusal(1))
        assertEquals(InstallRefusal.OTHER, InstallStatus.refusal(99))
        assertEquals(InstallRefusal.OTHER, InstallStatus.refusal(-42))
    }

    @Test fun constantsMatchTheFramework() {
        // Compile-time constants of android.jar: Kotlin inlines them, so no framework code runs here.
        assertEquals(PackageInstaller.STATUS_FAILURE, InstallStatus.FAILURE)
        assertEquals(PackageInstaller.STATUS_FAILURE_BLOCKED, InstallStatus.FAILURE_BLOCKED)
        assertEquals(PackageInstaller.STATUS_FAILURE_ABORTED, InstallStatus.FAILURE_ABORTED)
        assertEquals(PackageInstaller.STATUS_FAILURE_INVALID, InstallStatus.FAILURE_INVALID)
        assertEquals(PackageInstaller.STATUS_FAILURE_CONFLICT, InstallStatus.FAILURE_CONFLICT)
        assertEquals(PackageInstaller.STATUS_FAILURE_STORAGE, InstallStatus.FAILURE_STORAGE)
        assertEquals(PackageInstaller.STATUS_FAILURE_INCOMPATIBLE, InstallStatus.FAILURE_INCOMPATIBLE)
        assertEquals(PackageInstaller.STATUS_FAILURE_TIMEOUT, InstallStatus.FAILURE_TIMEOUT)
    }

    @Test fun pendingEqualToInstalledIsAnnounced() {
        assertEquals(PendingUpdate.Installed("0.12.0"), pendingUpdateOnOpen("0.12.0", "0.12.0"))
        assertEquals(PendingUpdate.Installed("0.12.0"), pendingUpdateOnOpen("v0.12.0", "0.12.0"))
    }

    @Test fun pendingNewerThanInstalledKeepsWaiting() {
        assertEquals(PendingUpdate.Waiting, pendingUpdateOnOpen("0.12.0", "0.11.3"))
    }

    @Test fun nothingOrALeftoverIsForgotten() {
        assertEquals(PendingUpdate.None, pendingUpdateOnOpen(null, "0.12.0"))
        assertEquals(PendingUpdate.None, pendingUpdateOnOpen("0.11.0", "0.12.0"))
        assertEquals(PendingUpdate.None, pendingUpdateOnOpen("banana", "0.12.0"))
        assertEquals(PendingUpdate.None, pendingUpdateOnOpen("banana", "banana"))
    }
}
