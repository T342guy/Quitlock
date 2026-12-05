import java.security.MessageDigest
import java.security.SecureRandom

plugins {
    id("com.android.application")
}

// Tester builds (docs/src/dev/building.md, "Tester builds"): the override
// code that removes one at once. It is made once on this computer and kept
// in android/tester-code.txt, which git ignores; only its hash goes into the
// APK. The phone hashes what is typed the same way (TesterOverride.kt).
val testerCodeFile: File = rootProject.file("tester-code.txt")
// Only a build that asks for a tester task reads or makes the code. Any
// other build gives the tester build type an empty hash, which no code
// matches (TesterOverride.kt), so a stray or damaged file breaks nothing else.
val buildsTester: Boolean = gradle.startParameter.taskNames.any { it.contains("qa", ignoreCase = true) }
val testerCodeSha256: String = if (!buildsTester) "" else run {
    // Crockford's base32: no I, L, O or U, so nothing is misread.
    val alphabet = "0123456789ABCDEFGHJKMNPQRSTVWXYZ"
    if (!testerCodeFile.exists()) {
        val random = SecureRandom()
        val code = (1..5).joinToString("-") { (1..4).map { alphabet[random.nextInt(32)] }.joinToString("") }
        testerCodeFile.writeText("$code\n")
    }
    val typed = testerCodeFile.readText().uppercase()
        .replace('O', '0').replace('I', '1').replace('L', '1')
        .filter { it in alphabet }
    check(typed.length == 20) { "${testerCodeFile.path} must hold a 20-character code; delete it to make a new one" }
    MessageDigest.getInstance("SHA-256").digest("quitlock tester override\n$typed".toByteArray())
        .joinToString("") { "%02x".format(it) }
}
if (buildsTester) {
    logger.lifecycle("Tester build: its override code is in ${testerCodeFile.path}")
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
        // configured and allowed only in dev and tester builds, so they can be
        // tested there first (docs/src/guide/browsers.md).
        buildConfigField("boolean", "TRUST_CANDIDATE_BROWSERS", "false")
    }

    buildFeatures {
        buildConfig = true
        resValues = true
    }

    buildTypes {
        debug {
            // Dev build: separate package ID, instant removal available.
            applicationIdSuffix = ".dev"
            resValue("string", "package_id", "org.quitlock.dev")
            buildConfigField("boolean", "TRUST_CANDIDATE_BROWSERS", "true")
        }
        release {
            // Signed only in CI. The release key never exists on a developer machine.
            isMinifyEnabled = false
        }
        // The tester build. Gradle refuses build type names that start with
        // "test", so it is "qa" here; everything the user sees says "tester".
        create("qa") {
            // Behaves as a release build in every way (not debuggable, not
            // test-only, adb kept off while armed), plus an override code
            // that removes it at once. Signed with the local debug key, so
            // it installs, and updates itself, like a release.
            initWith(getByName("release"))
            applicationIdSuffix = ".tester"
            resValue("string", "package_id", "org.quitlock.tester")
            signingConfig = signingConfigs.getByName("debug")
            matchingFallbacks += "release"
            buildConfigField("String", "TESTER_CODE_SHA256", "\"$testerCodeSha256\"")
            buildConfigField("boolean", "TRUST_CANDIDATE_BROWSERS", "true")
        }
    }

    // Code that must not be in a release build lives in its own source sets
    // (docs/src/design/invariants.md, invariant 5):
    //   src/debug          the dev build's instant removal and developer tools
    //   src/release        stubs that say those are absent (also in tester builds)
    //   src/qa             the tester build's override code
    //   src/noOverride     a stub that says the override is absent
    //   src/instantRemoval removal without the delay, for dev and tester builds
    sourceSets {
        getByName("debug") {
            kotlin.directories += listOf("src/noOverride/kotlin", "src/instantRemoval/kotlin")
        }
        getByName("release") {
            kotlin.directories += "src/noOverride/kotlin"
        }
        getByName("qa") {
            kotlin.directories += listOf("src/release/kotlin", "src/instantRemoval/kotlin")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

dependencies {
    implementation(project(":core"))

    androidTestImplementation("androidx.test:runner:1.7.0")
    androidTestImplementation("androidx.test.ext:junit:1.3.0")
    // To sign test bundles on the device, as the CLI would. Test code only.
    androidTestImplementation("org.bouncycastle:bcprov-jdk18on:1.87")
}
