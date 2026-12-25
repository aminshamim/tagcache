# Client libraries

There is one client per language, and they all behave the same way: the same methods, the same
errors, and the same rule that a value comes back exactly as you stored it. Each one talks to the
server's [HTTP JSON API](../reference/http-api.md).

| Language | Guide | Package name | Notes |
|---|---|---|---|
| Python | [Python](python.md) | `tagcache-client` (import `tagcache`) | Standard library only |
| JavaScript / TypeScript | [JavaScript](javascript.md) | `tagcache-client` | No runtime dependencies; Node 18+, browsers, Deno, Bun |
| Rust | [Rust](rust.md) | `tagcache-client` | Async, on `reqwest` |
| Go | [Go](go.md) | `github.com/aminshamim/tagcache/sdk/go` | Standard library only |
| .NET and ASP.NET Core | [.NET](dotnet.md) | `TagCache.Client`, `TagCache.AspNetCore` | Dependency injection and `IDistributedCache` |
| Java | [Java](java.md) | `io.github.aminshamim:tagcache-client` | Java 11+ |
| Kotlin | [Kotlin](kotlin.md) | `io.github.aminshamim:tagcache-client-kotlin` | Coroutines, on the Java client |
| PHP | [PHP](php.md) | `tagcache/sdk` | Laravel, Symfony and CakePHP integrations |
| Swift | [Swift](swift.md) | `TagCache` | `async`/`await` on URLSession |
| Mojo | [Mojo](mojo.md) | `tagcache` | A Mojo API over the Python client |

::: warning Only the JavaScript client is on a package registry
The JavaScript client is on npm as `tagcache-client`. The others are not published to PyPI, crates.io,
NuGet, Maven Central or Packagist yet: install them from the repository, as each guide describes. Until
they are published, a package with one of these names on a public registry is not this project. `tagcache` on PyPI, for one, is an unrelated library.
:::

## The same API everywhere

Names follow each language's conventions (`invalidate_tag` in Python, `invalidateTag` in JavaScript,
`InvalidateTagAsync` in .NET), but the set of operations is the same:

| Operation | What it does |
|---|---|
| `set` | Store a value, with optional tags and time to live |
| `add` | Store only if the key does not exist yet |
| `get` | Read a value; a missing key is "nothing", not an error |
| `get_entry` | Read the value with its tags, remaining time to live and creation time |
| `get_many` | Read several keys in one request |
| `delete`, `delete_many` | Remove one key or several |
| `increment`, `decrement` | Atomic counters |
| `invalidate_tag` | Remove every key with a tag |
| `invalidate_tags` | Remove keys with **any** or with **all** of several tags |
| `keys_by_tag` | List the keys that carry a tag |
| `search` | Find keys by tag, prefix or pattern |
| `flush` | Remove everything |
| `stats`, `health` | Server statistics, and whether the server is up |

Errors come in four kinds everywhere: **unauthorized** (wrong credentials), **invalid request** (the
server refused it, with a reason code such as `key_too_long`), **server** (any other HTTP error) and
**connection** (the server could not be reached or timed out).

The exact rules every client follows, and the checklist each one is tested against, are in
[Shared behaviour](contract.md).

## Other ways to connect

- **A Redis client.** Any Redis client can use the [Redis-compatible port](../reference/redis.md) for string caching.
- **The PHP extension.** A native extension for PHP lives in [`php-ext/`](https://github.com/aminshamim/tagcache/tree/main/php-ext).
- **Plain HTTP or TCP.** The [HTTP API](../reference/http-api.md) and [TCP protocol](../reference/tcp-protocol.md) are simple enough to call directly.
