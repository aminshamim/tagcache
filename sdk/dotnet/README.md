# TagCache for .NET

Client for [TagCache](https://github.com/aminshamim/tagcache), the in-memory cache with tag-based
invalidation, plus its ASP.NET Core integration.

| Package | What it is | Depends on |
|---|---|---|
| `TagCache.Client` | The client: `TagCacheClient` | nothing (`HttpClient` and `System.Text.Json` from .NET) |
| `TagCache.AspNetCore` | `AddTagCache()`, `IDistributedCache`, health check | `TagCache.Client` and ASP.NET Core itself |

Both target .NET 8.

Not on NuGet yet. Until it is, reference the projects from a checkout of the repository
(`dotnet add reference /path/to/tagcache/sdk/dotnet/src/TagCache.Client`) or pack them yourself with `dotnet pack`.

Once published:

```bash
dotnet add package TagCache.Client
dotnet add package TagCache.AspNetCore   # only for ASP.NET Core apps
```

## Quickstart

```csharp
using TagCache.Client;

using var cache = new TagCacheClient(new TagCacheOptions
{
    Url = new("http://127.0.0.1:8888"),
    Username = "admin",
    Password = "password",
});

await cache.SetAsync("user:42", """{"name":"Ada"}""", tags: ["users", "tenant:7"], ttl: TimeSpan.FromMinutes(1));
await cache.GetAsync("user:42");              // {"name":"Ada"}   (null when missing)
await cache.InvalidateTagAsync("tenant:7");   // removes every key tagged tenant:7
```

A runnable version is in [`examples/Quickstart`](examples/Quickstart): `dotnet run --project examples/Quickstart`.

Create one `TagCacheClient` and share it: it is thread-safe and reuses connections.
Values are strings and come back exactly as stored (`"42"` stays `"42"`); serialising objects is up to you.

### Options

| `TagCacheOptions` | Default | Meaning |
|---|---|---|
| `Url` | `http://127.0.0.1:8888` | Base URL of the server. A trailing `/` is ignored. |
| `Username`, `Password` | none | Sent as HTTP Basic auth on every request. |
| `Token` | none | Sent as `Authorization: Bearer <token>` instead of Basic auth when given. |
| `Timeout` | 5 seconds | Per request, covering connect and read. |

`new TagCacheClient(httpClient, options)` sends through an `HttpClient` you supply (and does not dispose it).

## Methods

Every method is asynchronous and takes an optional `CancellationToken` as its last argument.

| Method | Returns |
|---|---|
| `SetAsync(key, value, tags = null, ttl = null)` | nothing |
| `AddAsync(key, value, tags = null, ttl = null)` | `bool`: `true` if stored, `false` if the key already existed |
| `GetAsync(key)` | `string?`: the value, or `null` |
| `GetEntryAsync(key)` | `TagCacheEntry?`: value, tags, remaining lifetime, creation time; or `null` |
| `GetManyAsync(keys)` | `IReadOnlyDictionary<string, string>` of the keys that exist |
| `DeleteAsync(key)` | `bool`: `true` if the key existed |
| `DeleteManyAsync(keys)` | `int`: number removed |
| `IncrementAsync(key, by = 1, tags = null, ttl = null)` | `long`: the new value (the counter starts at `by` if missing) |
| `DecrementAsync(key, by = 1, tags = null, ttl = null)` | `long`: the new value |
| `InvalidateTagAsync(tag)` | `int`: number of keys removed |
| `InvalidateTagsAsync(tags, TagMatch.Any \| TagMatch.All)` | `int`: number removed; `Any` (default) = keys with at least one of the tags, `All` = keys with every tag |
| `KeysByTagAsync(tag, limit = null)` | `IReadOnlyList<string>` of key names |
| `SearchAsync(new TagCacheSearch { TagAny, TagAll, Prefix, Pattern, Limit })` | `IReadOnlyList<TagCacheEntry>` without values |
| `FlushAsync()` | `int`: number removed. Removes **everything** on the server |
| `StatsAsync()` | `TagCacheStats` |
| `HealthAsync()` | `bool`: `true` when the server is up; `false`, not an exception, when it is unreachable |

- `ttl` is a `TimeSpan`, sent as whole milliseconds rounded up to at least 1. `null` uses the server default (normally: never expires).
- For `IncrementAsync` / `DecrementAsync`, `tags` and `ttl` replace the key's tags and lifetime when given and leave them alone when `null`.
- `TagCacheEntry` is a record: `Key`, `Value` (`null` in search results), `Tags`, `TtlMs` (`null` = never expires), `CreatedMs` (Unix milliseconds).
- `TagCacheStats` is a record: `Hits`, `Misses`, `Puts`, `Invalidations`, `Items`, `Bytes`, `Tags`, `Evictions`, `UsedMemory`, `MaxMemory`, `HitRatio`, `EvictionPolicy`.

## Errors

A missing key is never an error: `GetAsync` returns `null`, `DeleteAsync` returns `false`.

| Exception | When |
|---|---|
| `TagCacheUnauthorizedException` | The server rejected the credentials (HTTP 401). |
| `TagCacheInvalidRequestException` | The server refused the request; `Code` says why: `key_too_long`, `value_too_large`, `too_many_tags`, `tag_too_long`, `out_of_memory`, … Also thrown, with `empty_key`, for an empty key. |
| `TagCacheServerException` | Any other unexpected HTTP status, in `StatusCode`. |
| `TagCacheConnectionException` | Could not connect, timed out, or the reply was not JSON. |

All derive from `TagCacheException`. Cancelling the `CancellationToken` you passed throws the usual
`OperationCanceledException`; `null` arguments throw `ArgumentNullException`.

```csharp
try
{
    await cache.SetAsync(key, value);
}
catch (TagCacheInvalidRequestException error) when (error.Code == "value_too_large")
{
    // too big to cache; carry on without
}
catch (TagCacheException)
{
    // the cache is down; carry on without
}
```

## ASP.NET Core

```csharp
using TagCache.Client;

builder.Services.AddTagCache(builder.Configuration.GetSection("TagCache"));
// or: builder.Services.AddTagCache(options => { options.Url = new("http://cache:8888"); options.Token = "..."; });

app.MapGet("/products/{id:int}", async (int id, TagCacheClient cache) =>
{
    var json = await cache.GetAsync($"product:{id}");
    if (json is null)
    {
        json = await LoadProductJsonAsync(id);
        await cache.SetAsync($"product:{id}", json, tags: ["products"], ttl: TimeSpan.FromMinutes(5));
    }

    return Results.Content(json, "application/json");
});

app.MapDelete("/products", (TagCacheClient cache) => cache.InvalidateTagAsync("products"));
```

```json
{ "TagCache": { "Url": "http://127.0.0.1:8888", "Username": "admin", "Password": "password", "Timeout": "00:00:05" } }
```

`AddTagCache` registers one singleton `TagCacheClient` whose `HttpClient` comes from `IHttpClientFactory`.
To add handlers (retries, logging), configure the named client:
`services.AddHttpClient(TagCacheServiceCollectionExtensions.HttpClientName).AddHttpMessageHandler<...>()`.

A runnable app is in [`examples/AspNetCoreSample`](examples/AspNetCoreSample).

### `IDistributedCache`: session state, output caching and friends

```csharp
builder.Services.AddTagCache(builder.Configuration.GetSection("TagCache"));
builder.Services.AddTagCacheDistributedCache(options =>
{
    options.KeyPrefix = "myapp:";      // put in front of every key
    options.Tags = ["myapp:cache"];    // put on every entry
});
builder.Services.AddSession();         // sessions now live in TagCache
```

Anything that uses `IDistributedCache` now stores its data in TagCache, and
`cache.InvalidateTagAsync("myapp:cache")` drops all of it at once.

How entries are stored:

- **Values** are `byte[]` in `IDistributedCache` and strings in TagCache, so they are stored Base64-encoded
  (about a third larger).
- **Absolute expiration** (`AbsoluteExpiration`, `AbsoluteExpirationRelativeToNow`) becomes the key's ttl.
  No expiration means the server default (normally: never expires).
- **Sliding expiration** works, at a price. TagCache cannot extend a ttl in place, so the entry is stored as
  `<sliding ms>:<absolute deadline in Unix ms, or 0>:<Base64>` and written again with a fresh ttl on every
  `Get` and `Refresh`. Reading a sliding entry therefore costs two requests, and a write that lands between
  the read and the rewrite can be overwritten by the older value. ASP.NET Core session state uses sliding
  expiration; prefer absolute expiration for your own entries.
- The synchronous methods (`Get`, `Set`, …) block on the asynchronous ones; use the `Async` methods.

### Health check

```csharp
builder.Services.AddHealthChecks().AddTagCache();
app.MapHealthChecks("/healthz");
```

Healthy while the server answers `GET /health`. That endpoint needs no credentials, so the check does not
prove yours are right.

## Running the tests

The tests need a TagCache server and the .NET 8 SDK. They read `TAGCACHE_URL` (default
`http://127.0.0.1:8888`), `TAGCACHE_USERNAME` (`admin`) and `TAGCACHE_PASSWORD` (`password`).

```bash
tagcache server &          # or: docker run -p 8888:8888 tagcache
cd sdk/dotnet && dotnet test
```

They only touch keys and tags starting with `sdktest:dotnet:` and never call `FlushAsync()`, so they are
safe to run against a shared server. `tests/TagCache.Client.Tests` covers the conformance checklist in
[`../README.md`](../README.md); `tests/TagCache.AspNetCore.Tests` covers the integration, including an
ASP.NET Core app keeping its session state in TagCache.

Without a local SDK:

```bash
docker run --rm --network host -v "$PWD":/src -w /src mcr.microsoft.com/dotnet/sdk:8.0 dotnet test
```

## License

MIT
