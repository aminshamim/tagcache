# TagCache client for Kotlin

Coroutine client for [TagCache](https://github.com/aminshamim/tagcache), an in-memory cache
server with tag-based invalidation. JVM 11+. It is a thin, idiomatic layer over the
[Java client](../java) (suspend functions, nullable results, named arguments, `kotlin.time.Duration`),
not a second HTTP implementation; implements the shared [client contract](../README.md).

## Install

Gradle:

Not on Maven Central yet. Until it is, run `./gradlew publishToMavenLocal` in `sdk/java` and then in `sdk/kotlin`, and add `mavenLocal()` to your repositories.

Once published:

```kotlin
dependencies {
    implementation("io.github.aminshamim:tagcache-client-kotlin:1.0.8")
}
```

Maven:

```xml
<dependency>
  <groupId>io.github.aminshamim</groupId>
  <artifactId>tagcache-client-kotlin</artifactId>
  <version>1.0.8</version>
</dependency>
```

It brings in `tagcache-client` and `kotlinx-coroutines-core`.

## Quickstart

```kotlin
import io.github.aminshamim.tagcache.kotlin.TagCache
import kotlin.time.Duration.Companion.minutes

val cache = TagCache("http://127.0.0.1:8888", username = "admin", password = "password")

cache.set("greeting", "hello")
cache.set("user:42", """{"name":"Ada"}""", tags = listOf("users", "tenant:7"), ttl = 1.minutes)

cache.get("user:42")             // {"name":"Ada"}, null when missing
cache.invalidateTag("tenant:7")  // removes every key tagged tenant:7
```

A runnable version is in [`examples/Quickstart.kt`](examples/Quickstart.kt):
`./gradlew quickstart` (it reads `TAGCACHE_URL`, default `http://127.0.0.1:8888`).

## Creating a client

| Parameter | Default | Meaning |
|---|---|---|
| `url` | `http://127.0.0.1:8888` | Base URL of the server. A trailing `/` is ignored. |
| `username`, `password` | `null` | Sent as HTTP Basic auth on every request when both are given. |
| `token` | `null` | Sent as `Authorization: Bearer <token>` instead of Basic auth when given. |
| `timeout` | `5.seconds` | Per request, covering connect and read. |

The constructor throws `IllegalArgumentException` unless the URL looks like `http://host:port` and
the timeout is positive. A `TagCache` is safe to share between coroutines and threads: create one
and reuse it. It has nothing to close.

## Functions

Every function is `suspend`: the request runs on `Dispatchers.IO`, so it is safe to call from any
dispatcher. Values are strings and are never parsed: storing `"42"` returns `"42"`.

| Function | Returns |
|---|---|
| `set(key, value, tags = emptyList(), ttl = null)` | `Unit` |
| `add(key, value, tags = emptyList(), ttl = null)` | `Boolean`: `true` if stored, `false` if the key already existed |
| `get(key)` | `String?`: `null` when missing |
| `getEntry(key)` | `Entry?`: value, tags, remaining lifetime, creation time |
| `getMany(keys)` | `Map<String, String>` with only the keys that exist |
| `delete(key)` | `Boolean`: `true` if the key existed |
| `deleteMany(keys)` | `Int`: number removed |
| `increment(key, by = 1, tags = null, ttl = null)` | `Long`: the new value |
| `decrement(key, by = 1, tags = null, ttl = null)` | `Long`: the new value |
| `invalidateTag(tag)` | `Int`: number of keys removed |
| `invalidateTags(tags, mode = TagMatch.ANY)` | `Int`: keys with at least one (`ANY`) / with every (`ALL`) tag removed |
| `keysByTag(tag, limit = null)` | `List<String>` of key names |
| `search(tagAny = null, tagAll = null, prefix = null, pattern = null, limit = null)` | `List<Entry>` without values |
| `flush()` | `Int`: number removed (removes **everything**) |
| `stats()` | `Stats` |
| `health()` | `Boolean`: `false` when the server is unreachable, never an exception |
| `getOrSet(key, tags = emptyList(), ttl = null) { compute() }` | `String`: the cached value, or the block's result after storing it |

`ttl` is a `kotlin.time.Duration`, sent as whole milliseconds rounded up to at least 1; `null`
uses the server default (normally: never expires). For `increment` / `decrement`, `tags` and `ttl`
replace the key's when given and are left alone when `null`.

```kotlin
val users = cache.search(prefix = "user:", tagAny = listOf("tenant:7"), limit = 100)

val profile = cache.getOrSet("profile:42", tags = listOf("users"), ttl = 5.minutes) {
    loadProfileJson(42)  // only runs on a miss
}
```

`getOrSet` does not lock: two callers that miss at the same moment both run the block.

## Types

`Entry` and `Stats` are Kotlin data classes of this library, not the Java client's classes, so you
get nullable properties instead of `Optional`, plus `copy`, destructuring and `equals`:

- `Entry(key: String, value: String?, tags: List<String>, ttlMs: Long?, createdMs: Long?)`, with
  `ttl: Duration?` computed from `ttlMs`. `value` is `null` in search results; `ttlMs == null`
  means the key never expires.
- `Stats(hits, misses, puts, invalidations, items, bytes, tags, evictions, usedMemory, maxMemory: Long, hitRatio: Double, evictionPolicy: String)`.

`TagMatch` and the exceptions **are** the Java client's types, re-exported from
`io.github.aminshamim.tagcache.kotlin` as type aliases: one import location for Kotlin code, and a
project that uses both clients catches a single set of exceptions.

## Errors

A missing key is never an error. Everything else is a `TagCacheException`:

| Exception | When |
|---|---|
| `UnauthorizedException` | HTTP 401. |
| `InvalidRequestException` | HTTP 400 or an `{"ok": false}` reply; `code` is the server's reason (`key_too_long`, `value_too_large`, `too_many_tags`, ...). Also thrown locally for an empty key (`empty_key`). |
| `ServerException` | Any other non-2xx status; `status` is the status code. |
| `ConnectionException` | Could not connect, timed out, or the reply was not the expected JSON. |

```kotlin
import io.github.aminshamim.tagcache.kotlin.ConnectionException
import io.github.aminshamim.tagcache.kotlin.InvalidRequestException

try {
    cache.set(key, value)
} catch (refused: InvalidRequestException) {
    if (refused.code != "value_too_large") throw refused
    // too big to cache: carry on without it
} catch (down: ConnectionException) {
    // the cache is unreachable: fall back to the source of truth
}
```

Cancelling a coroutine that is waiting on a request takes effect when the request returns (at
most `timeout` later), not mid-request.

## Running the tests

The tests are conformance tests against a running server (`tagcache server`). They read
`TAGCACHE_URL` (default `http://127.0.0.1:8888`), `TAGCACHE_USERNAME` (`admin`) and
`TAGCACHE_PASSWORD` (`password`), only touch keys and tags starting with `sdktest:kotlin:`,
and never call `flush()`.

```bash
./gradlew build   # compiles with all warnings as errors and runs the tests
```

The build uses the Java client from [`../java`](../java) through a Gradle composite build, so it
needs the whole `sdk/` folder checked out but nothing published. Sources are in `src/main/kotlin`,
tests in `tests`, the example in `examples`.

## License

MIT
