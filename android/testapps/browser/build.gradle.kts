// A code-free app that the device tests install to exercise app rules.
// Never shipped.
plugins {
    id("com.android.application")
}

android {
    namespace = "dev.t342.quitlock.testapp.browser"
    compileSdk = 37

    defaultConfig {
        applicationId = "dev.t342.quitlock.testapp.browser"
        minSdk = 29
        targetSdk = 37
        versionCode = 1
        versionName = "1"
    }
}
