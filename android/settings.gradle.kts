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
    }
}

rootProject.name = "quitlock"

// :core is plain Kotlin with no Android dependency: bundle verification, the
// tightening classifier and the countdown logic live there so they can be
// unit-tested on any JVM. :app is the Android application.
include(":core", ":app")

// Code-free apps that the device tests install to exercise app rules. Never shipped.
include(":testapps:browser", ":testapps:plain", ":testapps:hidden")
