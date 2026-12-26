plugins {
    id("com.android.application")
}

android {
    // Base package ID (docs/src/dev/decisions.md, "Package ID"). It cannot
    // change once phones run a release.
    namespace = "org.quitlock"
    compileSdk = 37

    defaultConfig {
        applicationId = "org.quitlock"
        minSdk = 29
        targetSdk = 37
        // Overridable for release tags and for building test updates:
        // -Pquitlock.versionCode=2 -Pquitlock.versionName=0.0.1
        versionCode = (findProperty("quitlock.versionCode") as String?)?.toInt() ?: 1
        versionName = (findProperty("quitlock.versionName") as String?) ?: "0.0.0"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        // The package of this build, for res/xml/shortcuts.xml, where
        // ${applicationId} is not filled in.
        resValue("string", "package_id", "org.quitlock")
        // Browsers not yet tested on a phone (Browsers.Support.CANDIDATE) are
        // configured in every build but allowed only in dev builds, so they
        // can be tested there first (docs/src/guide/browsers.md).
        buildConfigField("boolean", "TRUST_CANDIDATE_BROWSERS", "false")
    }

    buildFeatures {
        buildConfig = true
        resValues = true
    }

    buildTypes {
        debug {
            // Dev build: separate package ID, instant removal available. Its
            // tester mode (TesterMode.kt, switched in Settings) makes it
            // behave as a release otherwise.
            applicationIdSuffix = ".dev"
            resValue("string", "package_id", "org.quitlock.dev")
            buildConfigField("boolean", "TRUST_CANDIDATE_BROWSERS", "true")
        }
        release {
            // Signed only in CI. The release key never exists on a developer machine.
            isMinifyEnabled = false
        }
    }

    // Code that must not be in a release build lives in the debug source set
    // (docs/src/design/invariants.md, "No instant removal in release builds"):
    // instant removal and the developer tools. src/release holds stubs that
    // say they are absent.

    // The class files D8 turns into the APK's dex. No phone runs them, so
    // this is not tied to an Android version, only to what D8 can read
    // (docs/src/dev/building.md, "Kotlin and Java").
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_27
        targetCompatibility = JavaVersion.VERSION_27
    }

    // Test helpers from the core: the computer's side of the Wi-Fi handshake.
    sourceSets.getByName("androidTest") {
        kotlin.directories.add("../core/src/testShared/kotlin")
    }

    // Lint must run on a Java at least as new as the one built for.
    lint {
        toolchain {
            languageVersion.set(JavaLanguageVersion.of(27))
        }
    }
}

// One JDK for every build, whichever one runs Gradle.
java {
    toolchain {
        languageVersion.set(JavaLanguageVersion.of(27))
    }
}

dependencies {
    implementation(project(":core"))
    // The messages for a group's own server; CircleTransport.kt sends them.
    implementation(project(":circle"))
    // Logging and log dumps (Tracemark, docs/src/dev/debugging.md).
    implementation("com.github.T342guy.tracemark:tracemark:0.3.0")
    // Dev builds only: send the log live to a computer (LogStream). It holds
    // networking code, so it is never `implementation` and never in :core;
    // scripts/check-invariants.sh fails the build otherwise.
    debugImplementation("com.github.T342guy.tracemark:tracemark-otlp:0.3.0")

    androidTestImplementation("androidx.test:runner:1.7.0")
    androidTestImplementation("androidx.test.ext:junit:1.3.0")
    // To sign test bundles on the device, as the CLI would. Test code only.
    androidTestImplementation("org.bouncycastle:bcprov-jdk18on:1.87")
}
