pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
        // Tracemark (logging) is published through JitPack. Only its group may
        // come from there, so no other dependency can be swapped in by it.
        maven("https://jitpack.io") {
            content { includeGroup("com.github.T342guy.tracemark") }
        }
    }
}

rootProject.name = "quitlock"

// :core is plain Kotlin with no Android dependency: bundle verification, the
// tightening classifier and the countdown logic live there so they can be
// unit-tested on any JVM. :circle is the same for a group's own server: the
// messages and the phone's side of them. :app is the Android application.
include(":core", ":circle", ":app")

// A phone with QuitLock's real rules and no Android, for trying a group's
// server out and for that server's tests. Never shipped.
include(":simphone")

// Code-free apps that the device tests install to exercise app rules. Never shipped.
include(
    ":testapps:browser", ":testapps:plain", ":testapps:hidden",
    ":testapps:vpn", ":testapps:tabs", ":testapps:torbrowser",
    ":testapps:keyboard",
)
