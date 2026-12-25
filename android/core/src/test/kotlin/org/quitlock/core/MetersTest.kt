package org.quitlock.core

import dev.t342.tracemark.Metrics
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull

class MetersTest {
    /**
     * The whole list, so a new metric is looked at before it ships: a name
     * must never come from an app, a site or a key ("No monitoring").
     */
    @Test
    fun onlyTheseAreCounted() {
        assertNotNull(Meters.requests) // Any one of them registers them all.
        assertEquals(
            listOf(
                "upkeep.time_ms", "upkeep.failed_steps",
                "self_check.time_ms", "self_check.drift",
                "bundle.time_ms", "bundles.accepted", "bundles.refused",
                "connection.time_ms", "connections.refused", "connections.requests",
                "dns.test_time_ms", "dns.to_fallback", "dns.to_primary",
                "apps.judged", "apps.suspended",
                "group.sync_time_ms", "group.syncs_failed",
                "windows.opened", "failures.contained",
            ),
            Metrics.snapshot().map { it.name },
        )
    }
}
