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
        versionCode = 1
        versionName = "0.0.0"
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
}
