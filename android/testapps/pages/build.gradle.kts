// An app that shows a web page, as many apps do. The device tests install it
// to see which pages it can open. Never shipped.
plugins {
    id("com.android.application")
}

android {
    namespace = "org.quitlock.testapp.pages"
    compileSdk = 37

    defaultConfig {
        applicationId = "org.quitlock.testapp.pages"
        minSdk = 29
        targetSdk = 37
        versionCode = 1
        versionName = "1"
    }
}
