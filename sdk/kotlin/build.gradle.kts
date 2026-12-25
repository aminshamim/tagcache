import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    kotlin("jvm") version "2.5.0"
    `maven-publish`
}

group = "io.github.aminshamim"
version = "1.0.8"

repositories {
    mavenCentral()
}

// The layout every TagCache client shares: src/, tests/, examples/.
val examples: SourceSet by sourceSets.creating {
    kotlin.setSrcDirs(listOf("examples"))
    compileClasspath += sourceSets.main.get().output + sourceSets.main.get().compileClasspath
    runtimeClasspath += sourceSets.main.get().runtimeClasspath
}
sourceSets.test {
    kotlin.setSrcDirs(listOf("tests"))
}

dependencies {
    api("io.github.aminshamim:tagcache-client:1.0.8") // its exceptions and TagMatch are part of this API
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-core:1.11.0")

    testImplementation(kotlin("test"))
}

java {
    sourceCompatibility = JavaVersion.VERSION_11
    targetCompatibility = JavaVersion.VERSION_11
    withSourcesJar()
}

kotlin {
    compilerOptions {
        jvmTarget = JvmTarget.JVM_11
        freeCompilerArgs.add("-Xjdk-release=11")
        allWarningsAsErrors = true
    }
}

tasks.test {
    useJUnitPlatform()
    testLogging {
        events("passed", "skipped", "failed")
    }
}

// The quickstart is compiled by `gradle build` so it cannot rot; `gradle quickstart` runs it.
tasks.check {
    dependsOn(examples.classesTaskName)
}
tasks.register<JavaExec>("quickstart") {
    description = "Runs examples/Quickstart.kt against the server at TAGCACHE_URL."
    group = "application"
    classpath = examples.runtimeClasspath
    mainClass = "QuickstartKt"
}

publishing {
    publications {
        create<MavenPublication>("maven") {
            artifactId = "tagcache-client-kotlin"
            from(components["java"])
            pom {
                name = "TagCache client for Kotlin"
                description = "Coroutine client for TagCache, an in-memory cache server with tag-based invalidation."
                url = "https://github.com/aminshamim/tagcache"
                licenses {
                    license {
                        name = "MIT License"
                        url = "https://opensource.org/licenses/MIT"
                    }
                }
                developers {
                    developer {
                        id = "aminshamim"
                        url = "https://github.com/aminshamim"
                    }
                }
                scm {
                    url = "https://github.com/aminshamim/tagcache"
                    connection = "scm:git:https://github.com/aminshamim/tagcache.git"
                }
            }
        }
    }
}
