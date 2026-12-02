package org.quitlock

/**
 * Which kind of build this is (docs/src/dev/building.md): a dev build, a
 * tester build (a release build with an override code) or a release build.
 * The name is the one the CLI sees in the hello.
 */
enum class BuildKind(val wire: String) {
    DEV("dev"),
    TESTER("tester"),
    RELEASE("release");

    companion object {
        val current: BuildKind = when {
            BuildConfig.DEBUG -> DEV
            // The tester build's build type is "qa" (app/build.gradle.kts).
            BuildConfig.BUILD_TYPE == "qa" -> TESTER
            else -> RELEASE
        }
    }
}
