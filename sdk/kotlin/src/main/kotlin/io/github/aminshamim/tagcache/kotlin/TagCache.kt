package io.github.aminshamim.tagcache.kotlin

import io.github.aminshamim.tagcache.Search
import io.github.aminshamim.tagcache.SetOptions
import java.util.OptionalLong
import kotlin.time.Duration
import kotlin.time.Duration.Companion.seconds
import kotlin.time.toJavaDuration
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import io.github.aminshamim.tagcache.Entry as JavaEntry
import io.github.aminshamim.tagcache.TagCache as JavaTagCache

/**
 * A connection to one TagCache server.
 *
 * ```
 * val cache = TagCache("http://127.0.0.1:8888", username = "admin", password = "password")
 * cache.set("user:42", """{"name":"Ada"}""", tags = listOf("users", "tenant:7"), ttl = 1.minutes)
 * cache.get("user:42")             // {"name":"Ada"}, null when missing
 * cache.invalidateTag("tenant:7")  // removes every key tagged tenant:7
 * ```
 *
 * Values are strings and are never parsed: storing `"42"` returns `"42"`. Every function suspends
 * while the request runs on [Dispatchers.IO], and throws a [TagCacheException] when it fails; a
 * missing key is never an error. One instance is safe to share between coroutines and threads; it
 * reuses connections and holds nothing that needs closing.
 *
 * @param url base URL of the server; a trailing `/` is ignored.
 * @param username with [password], sent as HTTP Basic auth.
 * @param token sent as a bearer token instead of Basic auth when given.
 * @param timeout time allowed per request, covering connect and read.
 * @throws IllegalArgumentException unless [url] looks like `http://host:port` and [timeout] is positive.
 */
class TagCache(
    url: String = "http://127.0.0.1:8888",
    username: String? = null,
    password: String? = null,
    token: String? = null,
    timeout: Duration = 5.seconds,
) {
    private val client: JavaTagCache = JavaTagCache.builder().url(url).timeout(timeout.toJavaDuration()).apply {
        if (username != null && password != null) basicAuth(username, password)
        if (token != null) token(token)
    }.build()

    // ---- writing ------------------------------------------------------------------------

    /** Stores [value] under [key], replacing what was there. Without [ttl] the server default applies. */
    suspend fun set(key: String, value: String, tags: List<String> = emptyList(), ttl: Duration? = null): Unit =
        io { client.set(key, value, options(tags, ttl)) }

    /** Stores [value] only if [key] does not exist. `true` if it was stored. */
    suspend fun add(key: String, value: String, tags: List<String> = emptyList(), ttl: Duration? = null): Boolean =
        io { client.add(key, value, options(tags, ttl)) }

    /**
     * Adds [by] to a counter (created at [by] if missing) and returns the new value.
     * [tags] and [ttl], when given, replace the key's tags and lifetime.
     *
     * @throws InvalidRequestException when the stored value is not an integer.
     */
    suspend fun increment(key: String, by: Long = 1, tags: List<String>? = null, ttl: Duration? = null): Long =
        io { client.increment(key, by, options(tags, ttl)) }

    /** Subtracts [by] from a counter and returns the new value. See [increment]. */
    suspend fun decrement(key: String, by: Long = 1, tags: List<String>? = null, ttl: Duration? = null): Long =
        io { client.decrement(key, by, options(tags, ttl)) }

    // ---- reading ------------------------------------------------------------------------

    /** The value stored under [key], or `null`. */
    suspend fun get(key: String): String? = io { client.get(key).orElse(null) }

    /** The value with its tags, remaining lifetime and creation time, or `null`. */
    suspend fun getEntry(key: String): Entry? = io { client.getEntry(key).orElse(null)?.toKotlin() }

    /** Values for the keys that exist; missing keys are left out. */
    suspend fun getMany(keys: Collection<String>): Map<String, String> = io { client.getMany(keys) }

    /** Names of the keys carrying [tag], at most [limit] of them when given. */
    suspend fun keysByTag(tag: String, limit: Int? = null): List<String> =
        io { if (limit == null) client.keysByTag(tag) else client.keysByTag(tag, limit) }

    /** Finds keys by tags, key [prefix] or glob [pattern]. Entries come back without values. */
    suspend fun search(
        tagAny: List<String>? = null,
        tagAll: List<String>? = null,
        prefix: String? = null,
        pattern: String? = null,
        limit: Int? = null,
    ): List<Entry> {
        var query = Search()
        if (tagAny != null) query = query.tagAny(tagAny)
        if (tagAll != null) query = query.tagAll(tagAll)
        if (prefix != null) query = query.prefix(prefix)
        if (pattern != null) query = query.pattern(pattern)
        if (limit != null) query = query.limit(limit)
        return io { client.search(query).map { it.toKotlin() } }
    }

    // ---- removing -----------------------------------------------------------------------

    /** Removes one key. `true` if it existed. */
    suspend fun delete(key: String): Boolean = io { client.delete(key) }

    /** Removes several keys. Returns how many existed. */
    suspend fun deleteMany(keys: Collection<String>): Int = io { client.deleteMany(keys) }

    /** Removes every key carrying [tag]. Returns how many were removed. */
    suspend fun invalidateTag(tag: String): Int = io { client.invalidateTag(tag) }

    /** Removes the keys carrying any of [tags] (`TagMatch.ANY`) or all of them (`TagMatch.ALL`). */
    suspend fun invalidateTags(tags: Collection<String>, mode: TagMatch = TagMatch.ANY): Int =
        io { client.invalidateTags(tags, mode) }

    /** Removes everything on the server. Returns how many keys were removed. */
    suspend fun flush(): Int = io { client.flush() }

    // ---- server -------------------------------------------------------------------------

    /** Hit/miss counters, item count and memory figures. */
    suspend fun stats(): Stats = io {
        with(client.stats()) {
            Stats(
                hits, misses, puts, invalidations, items, bytes, tags, evictions,
                usedMemory, maxMemory, hitRatio, evictionPolicy,
            )
        }
    }

    /** `true` if the server is up. Needs no credentials; an unreachable server gives `false`, not an exception. */
    suspend fun health(): Boolean = io { client.health() }

    override fun toString(): String = client.toString() // the URL, never the credentials

    // ponytail: a cancelled coroutine is noticed when the request returns (within `timeout`), not mid-request.
    // Switch to runInterruptible, and unwrap the Java client's ConnectionException, if that ever matters.
    private suspend fun <T> io(block: () -> T): T = withContext(Dispatchers.IO) { block() }
}

/**
 * The value stored under [key]; when there is none, the result of [compute], which is stored
 * with [tags] and [ttl] before it is returned.
 *
 * Two callers that miss at the same moment both run [compute]; the later `set` wins.
 */
suspend fun TagCache.getOrSet(
    key: String,
    tags: List<String> = emptyList(),
    ttl: Duration? = null,
    compute: suspend () -> String,
): String = get(key) ?: compute().also { set(key, it, tags, ttl) }

private fun options(tags: List<String>?, ttl: Duration?): SetOptions {
    var options = SetOptions()
    if (tags != null) options = options.tags(tags)
    if (ttl != null) options = options.ttl(ttl.toJavaDuration())
    return options
}

private fun JavaEntry.toKotlin() = Entry(key, value.orElse(null), tags, ttlMs.orNull(), createdMs.orNull())

private fun OptionalLong.orNull(): Long? = if (isPresent) asLong else null
