# TagCache for Swift

Client for [TagCache](https://github.com/aminshamim/tagcache), the in-memory cache with
tag-based invalidation. Async/await over `URLSession`, no dependencies.
macOS 12+, iOS 15+, tvOS 15+, watchOS 8+ and Linux; Swift 5.9 or newer.

## Install

Swift Package Manager needs `Package.swift` at the root of a repository, and this
package lives in `sdk/swift/` of the TagCache repository. Until it is mirrored to a
repository of its own, clone TagCache and depend on the folder:

```swift
// Package.swift
dependencies: [
    .package(name: "TagCache", path: "../tagcache/sdk/swift"),
],
targets: [
    .target(name: "MyApp", dependencies: [.product(name: "TagCache", package: "TagCache")]),
]
```

In Xcode: File → Add Package Dependencies… → Add Local… and pick `sdk/swift`.

## Quickstart

```swift
import Foundation
import TagCache

let cache = TagCache(url: URL(string: "http://127.0.0.1:8888")!, username: "admin", password: "password")

try await cache.set("user:42", #"{"name":"Ada"}"#, tags: ["users", "tenant:7"], ttl: 60)
try await cache.get("user:42")             // #"{"name":"Ada"}"#  (nil when missing)
try await cache.invalidateTag("tenant:7")  // removes every key tagged tenant:7
```

A runnable version is in [`Examples/Quickstart`](Examples/Quickstart/main.swift):

```bash
swift run Quickstart
```

## Creating a client

```swift
TagCache(url:username:password:token:timeout:)
```

| Option | Default | Meaning |
|---|---|---|
| `url` | `http://127.0.0.1:8888` | Base URL of the server. A trailing `/` is ignored. |
| `username`, `password` | `nil` | Sent as HTTP Basic auth on every request. |
| `token` | `nil` | Sent as `Authorization: Bearer <token>` instead of Basic auth when given. |
| `timeout` | `5` | Seconds allowed per request. |

`TagCache` is a `Sendable` struct: create one, share it between tasks, and it reuses connections.

## Methods

Values are strings, stored and returned unchanged; encoding objects is up to you.
`ttl` is a `TimeInterval` in seconds (fractions allowed); `nil` means the server default,
normally "never expires". All methods are `async throws` except `health()`, which is only `async`.

| Method | Returns |
|---|---|
| `set(_ key, _ value, tags: = [], ttl: = nil)` | nothing |
| `add(_ key, _ value, tags: = [], ttl: = nil)` | `Bool`: `true` if stored, `false` if the key already existed |
| `get(_ key)` | `String?`: the value, `nil` when missing |
| `getEntry(_ key)` | `Entry?`: value, tags, remaining lifetime and creation time |
| `getMany(_ keys)` | `[String: String]` with only the keys that exist |
| `delete(_ key)` | `Bool`: `true` if the key existed |
| `deleteMany(_ keys)` | `Int`: number removed |
| `increment(_ key, by: = 1, tags: = nil, ttl: = nil)` | `Int`: the new value. `tags` / `ttl`, when given, replace the key's |
| `decrement(_ key, by: = 1, tags: = nil, ttl: = nil)` | `Int`: the new value |
| `invalidateTag(_ tag)` | `Int`: number of keys removed |
| `invalidateTags(_ tags, mode: = .any)` | `Int`: number removed. `.any` = keys with at least one of the tags, `.all` = keys with every tag |
| `keysByTag(_ tag, limit: = nil)` | `[String]`: key names |
| `search(tagAny:tagAll:prefix:pattern:limit:)` | `[Entry]` without values. Every argument is optional |
| `flush()` | `Int`: number removed. Empties the whole server |
| `stats()` | `Stats` |
| `health()` | `Bool`: `true` when the server answers; `false`, not an error, when it cannot be reached |

**`Entry`**: `key`, `value` (`nil` in search results), `tags`, `ttlMs` (milliseconds
remaining; `nil` = never expires), `createdMs` (Unix time in milliseconds).

**`Stats`**: `hits`, `misses`, `puts`, `invalidations`, `items`, `bytes`, `tags`, `evictions`,
`usedMemory`, `maxMemory`, `hitRatio`, `evictionPolicy`. Fields the server does not report are zero / empty.

## Errors

A missing key is never an error: `get` returns `nil`, `delete` returns `false`.
Everything else is a `TagCacheError`:

| Case | When |
|---|---|
| `.unauthorized` | HTTP 401: wrong or missing credentials. |
| `.invalidRequest(code:)` | The server refused the request. `code` is its reason: `key_too_long`, `value_too_large`, `too_many_tags`, `tag_too_long`, `out_of_memory`, … Also thrown locally for an empty key (`empty_key`) and a `ttl` that is not a finite number (`invalid_ttl`). |
| `.server(status:body:)` | Any other non-2xx status. |
| `.connection(_)` | Could not connect, timed out, or the reply was not valid JSON. |

```swift
do {
    try await cache.set(key, value)
} catch TagCacheError.invalidRequest(let code) {
    print("refused:", code)
} catch TagCacheError.connection(let reason) {
    print("cache is down:", reason)
}
```

## Running the tests

The tests talk to a real server and read `TAGCACHE_URL` (default `http://127.0.0.1:8888`),
`TAGCACHE_USERNAME` (`admin`) and `TAGCACHE_PASSWORD` (`password`).

```bash
tagcache server &
cd sdk/swift && swift test
```

They only touch keys and tags starting with `sdktest:swift:` and never call `flush()`,
so they are safe to run against a shared server.

## License

MIT, like TagCache itself.
