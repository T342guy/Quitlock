// A keyboard that did not come with the phone, for SecretPadTest.
// Never shipped.
plugins {
    id("com.android.application")
}

android {
    namespace = "org.quitlock.testapp.keyboard"
    compileSdk = 37

    defaultConfig {
        applicationId = "org.quitlock.testapp.keyboard"
        minSdk = 29
        targetSdk = 37
        versionCode = 1
        versionName = "1"
    }
}
