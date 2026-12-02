// A code-free app that the device tests install to exercise app rules.
// Never shipped.
plugins {
    id("com.android.application")
}

android {
    namespace = "org.quitlock.testapp.hidden"
    compileSdk = 37

    defaultConfig {
        applicationId = "org.quitlock.testapp.hidden"
        minSdk = 29
        targetSdk = 37
        versionCode = 1
        versionName = "1"
    }
}
