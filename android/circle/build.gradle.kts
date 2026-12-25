import org.jetbrains.kotlin.gradle.dsl.JvmTarget

// What a phone and a group's own server (QuitLock Circle) say to each other,
// and the phone's side of it (docs/src/protocol/group-server.md). Plain
// Kotlin, no Android and no networking: :app sends the messages, and the
// server's project builds this module from here, so both read one format.
plugins {
    id("org.jetbrains.kotlin.jvm")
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

dependencies {
    api(project(":core"))
    // The same libraries as :core, for the same reasons.
    implementation("org.bouncycastle:bcprov-jdk18on:1.87")
    implementation("com.github.T342guy.tracemark:tracemark:0.3.0")

    testImplementation(kotlin("test"))
}

tasks.test {
    useJUnitPlatform()
}
