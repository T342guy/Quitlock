package org.quitlock

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Run first by scripts/emulator-test.sh: the emulator reaches the DNS
 * filter's Private DNS port, as arming and the network tests need. Without
 * it every such test would fail in turn for one reason that is not the
 * app's, so the script stops and says so instead (docs/src/dev/testing.md).
 */
@RunWith(AndroidJUnit4::class)
class NetworkReadyTest {
    @Test
    fun theEmulatorReachesTheDnsFilter() {
        // Airplane mode off, then waits up to a minute for the connection.
        Device.setOffline(false)
    }
}
