// Run with a TagCache server on localhost:  ./gradlew quickstart

import io.github.aminshamim.tagcache.kotlin.TagCache
import io.github.aminshamim.tagcache.kotlin.getOrSet
import kotlin.time.Duration.Companion.minutes

suspend fun main() {
    val url = System.getenv("TAGCACHE_URL") ?: "http://127.0.0.1:8888"
    val cache = TagCache(url, username = "admin", password = "password")

    // Store two users, tagged by what they belong to, for one minute.
    cache.set("demo:user:1", """{"name":"Ada"}""", tags = listOf("demo:users", "demo:team:blue"), ttl = 1.minutes)
    cache.set("demo:user:2", """{"name":"Lin"}""", tags = listOf("demo:users", "demo:team:red"), ttl = 1.minutes)

    println(cache.get("demo:user:1"))       // {"name":"Ada"}
    println(cache.keysByTag("demo:users"))  // [demo:user:1, demo:user:2] (order not guaranteed)

    // Team blue changed: drop everything that depended on it, in one call.
    println(cache.invalidateTag("demo:team:blue"))  // 1
    println(cache.get("demo:user:1"))               // null
    println(cache.getEntry("demo:user:2"))          // Entry(key=demo:user:2, value=..., tags=[...], ...)

    // Read through the cache: the block only runs on a miss.
    println(cache.getOrSet("demo:user:3", tags = listOf("demo:users"), ttl = 1.minutes) { """{"name":"Sam"}""" })

    cache.invalidateTag("demo:users")
}
