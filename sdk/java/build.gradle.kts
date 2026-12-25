plugins {
    `java-library`
    `maven-publish`
}

group = "io.github.aminshamim"
version = "1.0.8"

repositories {
    mavenCentral()
}

// The layout every TagCache client shares: src/, tests/, examples/.
val examples: SourceSet by sourceSets.creating {
    java.setSrcDirs(listOf("examples"))
    compileClasspath += sourceSets.main.get().output
    runtimeClasspath += sourceSets.main.get().runtimeClasspath
}
sourceSets.test {
    java.setSrcDirs(listOf("tests"))
}

dependencies {
    implementation("com.google.code.gson:gson:2.15.0")

    testImplementation(platform("org.junit:junit-bom:5.14.5"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

java {
    withSourcesJar()
    withJavadocJar()
}

tasks.withType<JavaCompile>().configureEach {
    options.release = 11
    options.encoding = "UTF-8"
    options.compilerArgs.addAll(listOf("-Xlint:all", "-Werror"))
}

tasks.javadoc {
    (options as StandardJavadocDocletOptions).addBooleanOption("Xdoclint:all,-missing", true)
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
    description = "Runs examples/Quickstart.java against the server at TAGCACHE_URL."
    group = "application"
    classpath = examples.runtimeClasspath
    mainClass = "Quickstart"
}

publishing {
    publications {
        create<MavenPublication>("maven") {
            artifactId = "tagcache-client"
            from(components["java"])
            pom {
                name = "TagCache client"
                description = "Java client for TagCache, an in-memory cache server with tag-based invalidation."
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
