import org.jetbrains.kotlin.gradle.dsl.JvmTarget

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

// Test helpers the device tests use too (app/build.gradle.kts).
sourceSets.test {
    kotlin.srcDir("src/testShared/kotlin")
}

dependencies {
    // Ed25519 verification in pure Java, so it behaves the same on every
    // Android version from API 29 and on the JVM used for unit tests.
    implementation("org.bouncycastle:bcprov-jdk18on:1.87")
    // Logging (Tracemark, docs/src/dev/decisions.md). The JVM variant: no Android
    // dependency, so the core stays testable on any JVM. It holds no networking code.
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
