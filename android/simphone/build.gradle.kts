import org.jetbrains.kotlin.gradle.dsl.JvmTarget

// A simulated phone: QuitLock's real rules and the phone's side of :circle,
// with storage in memory and a clock that can be moved. For trying a group's
// server by hand and for that server's tests, never for real use or shipped
// (docs/src/dev/building.md, "The simulated phone").
plugins {
    id("org.jetbrains.kotlin.jvm")
    application
}

// The same Java as :app (docs/src/dev/building.md, "Kotlin and Java").
java {
    sourceCompatibility = JavaVersion.VERSION_27
    targetCompatibility = JavaVersion.VERSION_27
}

kotlin {
    jvmToolchain(27)
    compilerOptions {
        jvmTarget.set(JvmTarget.JVM_27)
        allWarningsAsErrors.set(true)
    }
}

application {
    mainClass.set("org.quitlock.circle.simphone.MainKt")
    applicationName = "simphone"
}

dependencies {
    api(project(":circle"))
    // The same libraries as :core, for the same reasons.
    implementation("org.bouncycastle:bcprov-jdk18on:1.87")
    implementation("com.github.T342guy.tracemark:tracemark:0.3.0")

    testImplementation(kotlin("test"))
}

tasks.test {
    useJUnitPlatform()
}

tasks.named<JavaExec>("run") { standardInput = System.`in` }
