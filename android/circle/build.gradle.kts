import org.jetbrains.kotlin.gradle.dsl.JvmTarget

// What a phone and a group's own server (QuitLock Circle) say to each other,
// and the phone's side of it (docs/src/protocol/group-server.md). Plain
// Kotlin, no Android and no networking: :app sends the messages. The server
// reads them with desktop/core/src/circle, and shared vectors hold the two to
// one format (docs/src/protocol/vectors.md, "Group server").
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
    testImplementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.13.0")
}

tasks.test {
    useJUnitPlatform()
    // The shared vectors live outside the Gradle project.
    val vectors = rootProject.layout.projectDirectory.dir("../protocol/vectors")
    inputs.dir(vectors).withPropertyName("vectors")
    systemProperty("quitlock.vectors", vectors.asFile.absolutePath)
}
