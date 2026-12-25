rootProject.name = "tagcache-client-kotlin"

// Build against the Java client next door instead of a published copy.
// The published POM still depends on io.github.aminshamim:tagcache-client.
includeBuild("../java") {
    dependencySubstitution {
        substitute(module("io.github.aminshamim:tagcache-client")).using(project(":"))
    }
}
