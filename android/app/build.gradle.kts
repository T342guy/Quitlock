plugins {
    id("com.android.application")
}

android {
    // Placeholder base package ID (QUITLOCK_SPEC.md section 18). It must be
    // fixed before the first signed release.
    namespace = "org.quitlock.app"
    compileSdk = 37

    defaultConfig {
        applicationId = "org.quitlock.app"
        minSdk = 29
        targetSdk = 37
        // Overridable for release tags and for building test updates:
        // -Pquitlock.versionCode=2 -Pquitlock.versionName=0.0.1
        versionCode = (findProperty("quitlock.versionCode") as String?)?.toInt() ?: 1
        versionName = (findProperty("quitlock.versionName") as String?) ?: "0.0.0"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }

    buildFeatures {
        buildConfig = true
    }

    buildTypes {
        debug {
            // Dev build: separate package ID, instant removal available.
            applicationIdSuffix = ".dev"
        }
        release {
            // Signed only in CI. The release key never exists on a developer machine.
            isMinifyEnabled = false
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
