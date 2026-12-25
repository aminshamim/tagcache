# TagCache client libraries

One client per language, all with the same methods and the same behaviour.
Each talks to the server's HTTP JSON API (default `http://127.0.0.1:8888`).

| Language | Folder | Package name |
|---|---|---|
| Rust | [`rust/`](rust) | `tagcache-client` |
| JavaScript / TypeScript | [`javascript/`](javascript) | `tagcache-client` |
| Python | [`python/`](python) | `tagcache-client` (import `tagcache`) |
| Go | [`go/`](go) | `github.com/aminshamim/tagcache/sdk/go` |
| .NET | [`dotnet/`](dotnet) | `TagCache.Client` |
| Java | [`java/`](java) | `io.github.aminshamim:tagcache-client` |
| Kotlin | [`kotlin/`](kotlin) | `io.github.aminshamim:tagcache-client-kotlin` |
| PHP | [`php/`](php) | `tagcache/sdk` |
| Swift | [`swift/`](swift) | `TagCache` |
| Mojo | [`mojo/`](mojo) | `tagcache` |

**Only the JavaScript client is published** (npm, `tagcache-client`). Install the others from this
repository, as each folder's README describes. The names above are the ones they will be published under; until then a
package with one of these names on a public registry is not this project (`tagcache` on PyPI, for
one, is an unrelated library).

Already using a Redis client? You do not need any of these: point it at port 6379
(see "Redis Compatibility" in the main README). These libraries add what Redis
clients cannot express: tags.

## Quick look (Python; every language reads the same)

```python
from tagcache import TagCache

cache = TagCache("http://127.0.0.1:8888", username="admin", password="password")
cache.set("user:42", '{"name":"Ada"}', tags=["users", "tenant:7"], ttl=60)
cache.get("user:42")              # '{"name":"Ada"}'  (None when missing)
cache.invalidate_tag("tenant:7")  # removes every key tagged tenant:7
```

## The contract

Every library in this folder implements exactly this. Method names follow each
language's naming convention (`invalidate_tag`, `invalidateTag`, `InvalidateTag`).
The reference implementation is [`python/`](python); the conformance checklist at
the end of this file is what each library's test suite covers.

### Creating a client

| Option | Default | Meaning |
|---|---|---|
| `url` | `http://127.0.0.1:8888` | Base URL of the server. A trailing `/` is ignored. |
| `username`, `password` | none | Sent as HTTP Basic auth on every request. |
| `token` | none | Sent as `Authorization: Bearer <token>` instead of Basic auth when given. |
| `timeout` | 5 seconds | Per request, covering connect and read. |

A client is safe to share between threads / tasks and reuses connections.
Where the language makes it natural (JavaScript, Swift, Kotlin, Rust, .NET) the
methods are asynchronous; elsewhere they block.

### Values, tags and lifetimes

- **Values are strings**, stored and returned byte-for-byte. The library never
  parses them: storing `"42"` returns `"42"`. Serialising objects is the caller's job.
- **Tags** are a list of strings; omitted means no tags.
- **`ttl`** is how long the key lives. Use the language's duration type where one
  is idiomatic (Go `time.Duration`, Rust `std::time::Duration`, .NET `TimeSpan`,
  Java/Kotlin `Duration`); otherwise a number of **seconds** (fractions allowed).
  It is sent to the server as integer `ttl_ms`, rounded up to at least 1 ms.
  Omitted means "use the server default" (normally: never expires).
- **Keys in URL paths** are percent-encoded as one path segment (so `/`, `?`, `#`,
  space and non-ASCII characters work).

### Methods

| Method | Request | Returns |
|---|---|---|
| `set(key, value, tags?, ttl?)` | `POST /put` `{key, value, tags, ttl_ms?}` | nothing |
| `add(key, value, tags?, ttl?)` | `POST /add` (same body) | `true` if stored, `false` if the key already existed (response field `added`) |
| `get(key)` | `GET /get/{key}` | the value, or null/None/nil/`Option::None` when the response is `{"error":"not_found"}` |
| `get_entry(key)` | `GET /keys/{key}?raw=true` | an `Entry`, or null when not found |
| `get_many(keys)` | `POST /keys/bulk/get` `{keys, raw: true}` | map of key → value containing only the keys that exist (from response `items[].key/.value`) |
| `delete(key)` | `POST /invalidate-key` `{key}` | `true` if the key existed (response field `success`) |
| `delete_many(keys)` | `POST /invalidate/keys` `{keys}` | number removed (`count`) |
| `increment(key, by = 1, tags?, ttl?)` | `POST /incr` `{key, by, tags?, ttl_ms?}` | the new integer value (`value`) |
| `decrement(key, by = 1, tags?, ttl?)` | `POST /decr` (same body) | the new integer value |
| `invalidate_tag(tag)` | `POST /invalidate-tag` `{tag}` | number of keys removed (`count`) |
| `invalidate_tags(tags, mode = "any")` | `POST /invalidate/tags` `{tags, mode}` | number removed. `mode` is `"any"` (keys with at least one of the tags) or `"all"` (keys with every tag) |
| `keys_by_tag(tag, limit?)` | `GET /keys-by-tag?tag=..&limit=..` | list of key names (`keys`) |
| `search(tag_any?, tag_all?, prefix?, pattern?, limit?)` | `POST /search` `{tag_any?, tag_all?, q?, pattern?, limit?}` (`prefix` is sent as `q`) | list of `Entry` without values (`keys[]`) |
| `flush()` | `POST /flush` (no body) | number removed (`count`) |
| `stats()` | `GET /stats` | `Stats` |
| `health()` | `GET /health` (no auth needed) | `true` when the server answers `{"status":"ok"}`; `false` on a connection failure instead of raising |

For `increment` / `decrement`, only include `tags` and `ttl_ms` in the body when
the caller passed them: when present they replace the key's tags and lifetime.

**`Entry`**: `key` (string), `value` (string; null/absent in `search` results),
`tags` (list of strings), `ttl_ms` (integer, time remaining; null = never expires),
`created_ms` (integer Unix time in milliseconds; may be null).

**`Stats`**: `hits`, `misses`, `puts`, `invalidations`, `items`, `bytes`, `tags`,
`evictions`, `used_memory`, `max_memory` (integers), `hit_ratio` (float),
`eviction_policy` (string). Unknown fields are ignored so newer servers keep working;
fields missing from an older server default to zero / empty.

Not covered on purpose: credential management and server settings
(`/auth/*`, `/config/*`). Those belong to the admin panel and the `tagcache` CLI.

### Errors

One base error type, `TagCacheError`, with these kinds (subclasses or enum
variants, whichever the language prefers):

| Kind | When |
|---|---|
| `Unauthorized` | HTTP 401. |
| `InvalidRequest` | HTTP 400, or a `200` whose body is `{"ok": false, "error": ...}` (non-numeric `increment`). Carries the server's `error` code, e.g. `key_too_long`, `value_too_large`, `too_many_tags`, `tag_too_long`, `out_of_memory`. |
| `Server` | Any other non-2xx status. Carries the status code. |
| `Connection` | Could not connect, timed out, or the response was not valid JSON. |

A missing key is never an error: `get` returns null, `delete` returns `false`.
Arguments are validated before sending only where the server cannot: an empty
key raises `InvalidRequest` locally (an empty path segment would hit a different route).

## Layout of each library

```
sdk/<language>/
  README.md        install, quickstart, full method list, how to run the tests
  <manifest>       the ecosystem's package file, version matching the server (1.0.8), MIT
  src/…            the client (one small module; standard library HTTP where it exists)
  tests/…          conformance tests against a running server
  examples/…       one runnable quickstart
```

## Running the tests

The tests need a TagCache server. They read:

| Variable | Default |
|---|---|
| `TAGCACHE_URL` | `http://127.0.0.1:8888` |
| `TAGCACHE_USERNAME` | `admin` |
| `TAGCACHE_PASSWORD` | `password` |

```bash
tagcache server &          # or: docker run -p 8888:8888 tagcache
cd sdk/python && python -m unittest
```

Tests only touch keys and tags that start with `sdktest:<language>:` and never
call `flush()` on a shared server, so they are safe to run next to each other.

### Conformance checklist

Each library's tests cover, at minimum:

1. `set` then `get` returns the same string; a value that looks like JSON or a number (`"42"`, `{"a":1}`) comes back unchanged as a string.
2. `get` of a missing key returns null; `delete` of a missing key returns `false`.
3. A key containing `/`, a space, `?`, `#` and a non-ASCII character round-trips through `set`, `get`, `get_entry` and `delete`.
4. `add` returns `true` the first time and `false` the second, leaving the first value.
5. `increment` / `decrement` return the new value; `increment` on a non-numeric value raises `InvalidRequest`.
6. `ttl`: `get_entry` reports a `ttl_ms` no greater than what was set and greater than zero; a key set with a very short ttl is gone after it passes.
7. `get_entry` returns key, value, tags; returns null for a missing key.
8. `get_many` returns only existing keys, values unchanged.
9. `delete_many` returns the number removed.
10. `invalidate_tag` removes exactly the tagged keys and returns the count.
11. `invalidate_tags` with `"any"` and with `"all"` remove the right sets.
12. `keys_by_tag` lists the tagged keys; `limit` is honoured.
13. `search` by `tag_any`, `tag_all`, `prefix` and `pattern` finds the expected keys.
14. `stats` returns numbers; `items` is at least the number of keys the test holds.
15. `health` returns `true`; against an unreachable port it returns `false`.
16. Wrong password raises `Unauthorized`; an unreachable server raises `Connection` from `get`.
17. A key longer than the server limit (1025 characters) raises `InvalidRequest` with code `key_too_long`.
18. A bearer `token` (obtained in the test via `POST /auth/login`) authenticates.
