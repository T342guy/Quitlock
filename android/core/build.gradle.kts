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
