package io.github.aminshamim.tagcache.kotlin

import java.net.URI
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlin.time.Duration.Companion.milliseconds
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking

private val URL = System.getenv("TAGCACHE_URL") ?: "http://127.0.0.1:8888"
private val USERNAME = System.getenv("TAGCACHE_USERNAME") ?: "admin"
private val PASSWORD = System.getenv("TAGCACHE_PASSWORD") ?: "password"
private const val P = "sdktest:kotlin:" // every key and tag these tests touch starts with this
private const val UNREACHABLE = "http://127.0.0.1:1"

/** Conformance tests (the checklist in sdk/README.md). They need a running server; see README.md. */
class ConformanceTest {
    private val cache = TagCache(URL, username = USERNAME, password = PASSWORD)

    @BeforeTest
    @AfterTest
    fun removeTestKeys(): Unit = runBlocking {
        cache.deleteMany(cache.search(prefix = P, limit = 10_000).map { it.key })
    }

    /** Declared to return Unit: JUnit silently skips a test method that returns anything else. */
    private fun test(block: suspend CoroutineScope.() -> Unit): Unit = runBlocking(block = block)

    private suspend fun setTagged(name: String, vararg tags: String) = cache.set(P + name, "x", tags = tags.toList())

    private suspend fun existing(vararg names: String) = cache.getMany(names.map { P + it }).keys

    private fun List<Entry>.keys() = map { it.key }.toSet()

    @Test
    fun `01 values are returned unchanged`() = test {
        for (value in listOf("hello", "42", """{"a":1}""", "", "línea\n2")) {
            cache.set(P + "v", value)
            assertEquals(value, cache.get(P + "v"))
        }
    }

    @Test
    fun `02 missing key`() = test {
        assertNull(cache.get(P + "missing"))
        assertFalse(cache.delete(P + "missing"))
    }

    @Test
    fun `03 awkward key`() = test {
        val key = P + "a/b c?d#e=ü%41+f"
        cache.set(key, "x", tags = listOf(P + "awkward"))
        assertEquals("x", cache.get(key))
        assertEquals(key, cache.getEntry(key)?.key)
        assertEquals(listOf(key), cache.keysByTag(P + "awkward"))
        assertTrue(cache.delete(key))
        assertNull(cache.get(key))
    }

    @Test
    fun `04 add`() = test {
        assertTrue(cache.add(P + "once", "first"))
        assertFalse(cache.add(P + "once", "second"))
        assertEquals("first", cache.get(P + "once"))
    }

    @Test
    fun `05 counters`() = test {
        assertEquals(1, cache.increment(P + "n"))
        assertEquals(11, cache.increment(P + "n", 10))
        assertEquals(7, cache.decrement(P + "n", 4))
        assertEquals(6, cache.decrement(P + "n"))
        cache.set(P + "word", "abc")
        assertFailsWith<InvalidRequestException> { cache.increment(P + "word") }
    }

    @Test
    fun `05 counter tags and ttl replace the key's only when given`() = test {
        cache.increment(P + "n", tags = listOf(P + "counters"), ttl = 60.seconds)
        cache.increment(P + "n")
        val kept = assertNotNull(cache.getEntry(P + "n"))
        assertEquals(listOf(P + "counters"), kept.tags)
        assertNotNull(kept.ttl)
        assertEquals(1, cache.decrement(P + "n", tags = listOf(P + "other")))
        assertEquals(listOf(P + "other"), cache.getEntry(P + "n")?.tags)
    }

    @Test
    fun `06 ttl`() = test {
        cache.set(P + "ttl", "x", ttl = 60.seconds)
        val entry = assertNotNull(cache.getEntry(P + "ttl"))
        val remaining = assertNotNull(entry.ttlMs)
        assertTrue(remaining in 1..60_000, "remaining: $remaining")
        assertEquals(remaining.milliseconds, entry.ttl)
        cache.set(P + "forever", "x")
        assertNull(cache.getEntry(P + "forever")?.ttlMs)
        cache.set(P + "brief", "x", ttl = 50.milliseconds)
        delay(200)
        assertNull(cache.get(P + "brief"))
    }

    @Test
    fun `07 getEntry`() = test {
        cache.set(P + "e", "42", tags = listOf(P + "t1", P + "t2"))
        val entry = assertNotNull(cache.getEntry(P + "e"))
        assertEquals(P + "e", entry.key)
        assertEquals("42", entry.value)
        assertEquals(setOf(P + "t1", P + "t2"), entry.tags.toSet())
        assertTrue(assertNotNull(entry.createdMs) > 0)
        assertNull(cache.getEntry(P + "missing"))
    }

    @Test
    fun `08 getMany`() = test {
        cache.set(P + "m1", "1")
        cache.set(P + "m2", """{"b":2}""")
        assertEquals(
            mapOf(P + "m1" to "1", P + "m2" to """{"b":2}"""),
            cache.getMany(listOf(P + "m1", P + "m2", P + "missing")),
        )
    }

    @Test
    fun `09 deleteMany`() = test {
        cache.set(P + "d1", "x")
        cache.set(P + "d2", "x")
        assertEquals(2, cache.deleteMany(listOf(P + "d1", P + "d2", P + "missing")))
    }

    @Test
    fun `10 invalidateTag`() = test {
        setTagged("a", P + "red")
        setTagged("b", P + "red", P + "blue")
        setTagged("c", P + "blue")
        assertEquals(2, cache.invalidateTag(P + "red"))
        assertEquals(setOf(P + "c"), existing("a", "b", "c"))
    }

    @Test
    fun `11 invalidateTags`() = test {
        suspend fun fill() {
            setTagged("a", P + "red")
            setTagged("b", P + "red", P + "blue")
            setTagged("c", P + "green")
        }
        fill()
        assertEquals(1, cache.invalidateTags(listOf(P + "red", P + "blue"), mode = TagMatch.ALL))
        assertEquals(setOf(P + "a", P + "c"), existing("a", "b", "c"))
        fill()
        assertEquals(2, cache.invalidateTags(listOf(P + "red", P + "blue")))
        assertEquals(setOf(P + "c"), existing("a", "b", "c"))
    }

    @Test
    fun `12 keysByTag`() = test {
        for (name in listOf("a", "b", "c")) setTagged(name, P + "group")
        assertEquals(setOf(P + "a", P + "b", P + "c"), cache.keysByTag(P + "group").toSet())
        assertEquals(2, cache.keysByTag(P + "group", limit = 2).size)
    }

    @Test
    fun `13 search`() = test {
        setTagged("s:1", P + "red")
        setTagged("s:2", P + "red", P + "blue")
        setTagged("other", P + "blue")
        assertEquals(setOf(P + "other", P + "s:1", P + "s:2"), cache.search(tagAny = listOf(P + "red", P + "blue")).keys())
        assertEquals(setOf(P + "s:2"), cache.search(tagAll = listOf(P + "red", P + "blue")).keys())
        assertEquals(setOf(P + "s:1", P + "s:2"), cache.search(prefix = P + "s:").keys())
        assertEquals(setOf(P + "s:1", P + "s:2"), cache.search(pattern = P + "s:?").keys())
        assertEquals(1, cache.search(prefix = P + "s:", limit = 1).size)
        val found = cache.search(tagAll = listOf(P + "red", P + "blue")).single()
        assertNull(found.value)
        assertEquals(setOf(P + "blue", P + "red"), found.tags.toSet())
    }

    @Test
    fun `14 stats`() = test {
        cache.set(P + "counted", "x")
        val stats = cache.stats()
        assertTrue(stats.items >= 1)
        assertTrue(stats.puts >= 1)
        assertTrue(stats.hitRatio in 0.0..1.0)
    }

    @Test
    fun `15 health`() = test {
        assertTrue(cache.health())
        assertTrue(TagCache("$URL/").health(), "no credentials, trailing slash")
        assertFalse(TagCache(UNREACHABLE, timeout = 1.seconds).health())
    }

    @Test
    fun `16 errors`() = test {
        assertFailsWith<UnauthorizedException> { TagCache(URL, username = USERNAME, password = "wrong-$PASSWORD").get(P + "x") }
        assertFailsWith<ConnectionException> { TagCache(UNREACHABLE, timeout = 1.seconds).get(P + "x") }
        assertEquals("empty_key", assertFailsWith<InvalidRequestException> { cache.get("") }.code)
        assertFailsWith<IllegalArgumentException> { TagCache("localhost:8888") }
        // The server answers unknown routes with its admin page: a 200 that is not JSON.
        val failure = assertFailsWith<TagCacheException> { TagCache("$URL/sdktest-no-such-path").stats() }
        assertTrue(failure is ConnectionException)
    }

    @Test
    fun `17 key too long`() = test {
        val raised = assertFailsWith<InvalidRequestException> { cache.set(P + "k".repeat(1025), "x") }
        assertEquals("key_too_long", raised.code)
    }

    @Test
    fun `18 token`() = test {
        val login = HttpRequest.newBuilder(URI.create("$URL/auth/login"))
            .header("Content-Type", "application/json")
            .POST(HttpRequest.BodyPublishers.ofString("""{"username":"$USERNAME","password":"$PASSWORD"}"""))
            .build()
        val reply = HttpClient.newHttpClient().send(login, HttpResponse.BodyHandlers.ofString()).body()
        val token = assertNotNull(Regex(""""token"\s*:\s*"([^"]+)"""").find(reply), reply).groupValues[1]

        // The Basic credentials are wrong on purpose: the token is what must be sent.
        val withToken = TagCache(URL, username = USERNAME, password = "wrong-$PASSWORD", token = token)
        withToken.set(P + "tok", "x")
        assertEquals("x", withToken.get(P + "tok"))
    }

    @Test
    fun `19 getOrSet computes once and stores with tags and ttl`() = test {
        var computed = 0
        suspend fun read() = cache.getOrSet(P + "lazy", tags = listOf(P + "lazy-tag"), ttl = 60.seconds) { "value ${++computed}" }
        assertEquals("value 1", read())
        assertEquals("value 1", read())
        assertEquals(1, computed)
        val stored = assertNotNull(cache.getEntry(P + "lazy"))
        assertEquals(listOf(P + "lazy-tag"), stored.tags)
        assertNotNull(stored.ttlMs)
    }

    @Test
    fun `20 one client is shared between coroutines`() = test {
        (0 until 64).map { n -> async { cache.set(P + "task:$n", "value $n") } }.awaitAll()
        val values = (0 until 64).map { n -> async { cache.get(P + "task:$n") } }.awaitAll()
        assertEquals((0 until 64).map { "value $it" }, values)
    }
}
