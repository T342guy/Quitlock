import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("org.jetbrains.kotlin.jvm")
}

java {
    sourceCompatibility = JavaVersion.VERSION_17
    targetCompatibility = JavaVersion.VERSION_17
}

kotlin {
    compilerOptions {
        jvmTarget.set(JvmTarget.JVM_17)
        allWarningsAsErrors.set(true)
    }
}

dependencies {
    // Ed25519 verification in pure Java, so it behaves the same on every
    // Android version from API 29 and on the JVM used for unit tests.
    implementation("org.bouncycastle:bcprov-jdk18on:1.87")
    // Logging (Tracemark, docs/src/dev/decisions.md). The JVM variant: no Android
    // dependency, so the core stays testable on any JVM. It holds no networking code.
    implementation("com.github.T342guy.tracemark:tracemark:0.2.0")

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
