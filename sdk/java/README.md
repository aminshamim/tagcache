# TagCache client for Java

Blocking client for [TagCache](https://github.com/aminshamim/tagcache), an in-memory cache
server with tag-based invalidation. Java 11+, built on `java.net.http.HttpClient`, with Gson as
its only dependency; implements the shared [client contract](../README.md).

Writing Kotlin? Use the [coroutine client](../kotlin), a thin layer over this one.

## Install

Gradle:

Not on Maven Central yet. Until it is, run `./gradlew publishToMavenLocal` in `sdk/java` and add `mavenLocal()` to your repositories.

Once published:

```kotlin
dependencies {
    implementation("io.github.aminshamim:tagcache-client:1.0.8")
}
```

Maven:

```xml
<dependency>
  <groupId>io.github.aminshamim</groupId>
  <artifactId>tagcache-client</artifactId>
  <version>1.0.8</version>
</dependency>
```

## Quickstart

```java
import io.github.aminshamim.tagcache.SetOptions;
import io.github.aminshamim.tagcache.TagCache;
import java.time.Duration;

TagCache cache = TagCache.builder()
        .url("http://127.0.0.1:8888")
        .basicAuth("admin", "password")
        .build();

cache.set("greeting", "hello");
cache.set("user:42", "{\"name\":\"Ada\"}", new SetOptions().tags("users", "tenant:7").ttl(Duration.ofMinutes(1)));

cache.get("user:42");             // Optional[{"name":"Ada"}], empty when missing
cache.invalidateTag("tenant:7");  // removes every key tagged tenant:7
```

A runnable version is in [`examples/Quickstart.java`](examples/Quickstart.java):
`./gradlew quickstart` (it reads `TAGCACHE_URL`, default `http://127.0.0.1:8888`).

## Creating a client

| Builder method | Default | Meaning |
|---|---|---|
| `.url(url)` | `http://127.0.0.1:8888` | Base URL of the server. A trailing `/` is ignored. |
| `.basicAuth(username, password)` | none | Sent as HTTP Basic auth on every request. |
| `.token(token)` | none | Sent as `Authorization: Bearer <token>` instead of Basic auth. |
| `.timeout(duration)` | 5 seconds | Per request, covering connect and read. |

`build()` throws `IllegalArgumentException` unless the URL looks like `http://host:port` and the
timeout is positive. A `TagCache` is immutable and thread-safe: create one and share it. It reuses
connections and has nothing to close.

## Methods

Every method blocks until the server answers. Values are strings and are never parsed: storing
`"42"` returns `"42"`.

| Method | Returns |
|---|---|
| `set(key, value)` / `set(key, value, SetOptions)` | nothing |
| `add(key, value)` / `add(key, value, SetOptions)` | `boolean`: `true` if stored, `false` if the key already existed |
| `get(key)` | `Optional<String>`: empty when missing |
| `getEntry(key)` | `Optional<Entry>`: value, tags, remaining lifetime, creation time |
| `getMany(keys)` | `Map<String, String>` with only the keys that exist |
| `delete(key)` | `boolean`: `true` if the key existed |
| `deleteMany(keys)` | `int`: number removed |
| `increment(key)` / `increment(key, by)` / `increment(key, by, SetOptions)` | `long`: the new value |
| `decrement(key)` / `decrement(key, by)` / `decrement(key, by, SetOptions)` | `long`: the new value |
| `invalidateTag(tag)` | `int`: number of keys removed |
| `invalidateTags(tags, TagMatch.ANY \| TagMatch.ALL)` | `int`: keys with at least one / with every tag removed |
| `keysByTag(tag)` / `keysByTag(tag, limit)` | `List<String>` of key names |
| `search(Search)` | `List<Entry>` without values |
| `flush()` | `int`: number removed (removes **everything**) |
| `stats()` | `Stats` |
| `health()` | `boolean`: `false` when the server is unreachable, never an exception |

`new SetOptions().tags(..).ttl(Duration)` carries the optional tags and lifetime. The lifetime is
sent as whole milliseconds, rounded up to at least 1; leaving it out uses the server default
(normally: never expires). For `increment` / `decrement`, tags and lifetime replace the key's when
set and are left alone otherwise.

`Search` filters by `tagAny`, `tagAll`, `prefix`, `pattern` (glob) and `limit`; set what you need:

```java
List<Entry> users = cache.search(new Search().prefix("user:").tagAny("tenant:7").limit(100));
```

`SetOptions` and `Search` are immutable (each method returns a copy), so they are safe to keep in constants.

`Entry` has `getKey()`, `getValue()` (`Optional<String>`; empty in search results), `getTags()`,
`getTtlMs()` (`OptionalLong`; empty = never expires) and `getCreatedMs()` (`OptionalLong`, Unix milliseconds).

`Stats` has `getHits()`, `getMisses()`, `getPuts()`, `getInvalidations()`, `getItems()`, `getBytes()`,
`getTags()`, `getEvictions()`, `getUsedMemory()`, `getMaxMemory()` (all `long`), `getHitRatio()`
(`double`) and `getEvictionPolicy()` (`String`).

## Errors

A missing key is never an error. Everything else is an unchecked `TagCacheException`:

| Exception | When |
|---|---|
| `UnauthorizedException` | HTTP 401. |
| `InvalidRequestException` | HTTP 400 or an `{"ok": false}` reply; `getCode()` is the server's reason (`key_too_long`, `value_too_large`, `too_many_tags`, ...). Also thrown locally for an empty key (`empty_key`). |
| `ServerException` | Any other non-2xx status; `getStatus()` is the status code. |
| `ConnectionException` | Could not connect, timed out, or the reply was not the expected JSON. |

```java
try {
    cache.set(key, value);
} catch (InvalidRequestException refused) {
    if (!refused.getCode().equals("value_too_large")) {
        throw refused;
    }
    // too big to cache: carry on without it
} catch (ConnectionException down) {
    // the cache is unreachable: fall back to the source of truth
}
```

## Running the tests

The tests are conformance tests against a running server (`tagcache server`). They read
`TAGCACHE_URL` (default `http://127.0.0.1:8888`), `TAGCACHE_USERNAME` (`admin`) and
`TAGCACHE_PASSWORD` (`password`), only touch keys and tags starting with `sdktest:java:`,
and never call `flush()`.

```bash
./gradlew build   # compiles with -Xlint:all -Werror and runs the tests
```

Sources are in `src/main/java`, tests in `tests`, the example in `examples`.

## License

MIT
