package org.quitlock

/**
 * Dev and release stub. Only a tester build has an override code; this
 * exists only so shared code can see that it is absent.
 */
object TesterOverride {
    val hook: TesterOverrideHook? = null
}
