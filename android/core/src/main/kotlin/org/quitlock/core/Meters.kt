package org.quitlock.core

import dev.t342.tracemark.Counter
import dev.t342.tracemark.Histogram
import dev.t342.tracemark.Metrics

/**
 * Every number the phone app counts or times for its log (Tracemark's
 * metrics, docs/src/dev/debugging.md, "Metrics"). They are kept in memory
 * from the start of the process, and shown in a log dump and, in a dev
 * build, on the live stream.
 *
 * All in one place, because asking Tracemark for one name as two kinds of
 * metric throws, and so that a new one is seen for what it counts: a name is
 * fixed text and never made from an app, a site or a key
 * (docs/src/design/invariants.md, "No monitoring").
 */
object Meters {
    val upkeepTime = time("upkeep.time_ms", "One upkeep run")
    val upkeepFailedSteps = count("upkeep.failed_steps", "Upkeep steps that threw")

    val selfCheckTime = time("self_check.time_ms", "One self-check, while armed")
    val selfCheckDrift = count("self_check.drift", "Settings found changed, repaired or not")

    val bundleTime = time("bundle.time_ms", "Checking and applying one bundle")
    val bundlesAccepted = count("bundles.accepted", "Bundles with the result ok")
    val bundlesRefused = count("bundles.refused", "Bundles with any other result")

    val connectionTime = time("connection.time_ms", "One connection from a computer, start to end")
    val connectionsRefused = count("connections.refused", "Connections turned away: wrong peer, too many, or a locked phone")
    val requests = count("connections.requests", "Requests answered, bundles not included")

    val dnsTestTime = time("dns.test_time_ms", "Android's test of a DNS filter before it is set")
    val dnsToFallback = count("dns.to_fallback", "Moves to the fallback filter")
    val dnsToPrimary = count("dns.to_primary", "Moves back from the fallback filter")

    val appsJudged = count("apps.judged", "New apps the rules looked at")
    val appsSuspended = count("apps.suspended", "Times an app was suspended, again included")

    val groupSyncTime = time("group.sync_time_ms", "One sync with a group's own server")
    val groupSyncsFailed = count("group.syncs_failed", "Syncs that got no usable answer")

    val windowsOpened = count("windows.opened", "Debugging windows opened")
    val failuresContained = count("failures.contained", "Failures that ended one connection or task only")

    private fun count(name: String, what: String): Counter = Metrics.counter(name, what)

    private fun time(name: String, what: String): Histogram = Metrics.histogram(name, what)
}
