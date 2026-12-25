# TagCache client for Go

Client for [TagCache](https://github.com/aminshamim/tagcache), an in-memory cache server
with tag-based invalidation. Standard library only, no dependencies; implements the shared
[client contract](../README.md).

## Install

This works once the `sdk/go` folder is on the repository's default branch; a version can be pinned once a `sdk/go/vX.Y.Z` tag exists.

```bash
go get github.com/aminshamim/tagcache/sdk/go
```

Requires Go 1.21 or newer. The package name is `tagcache`.

## Quickstart

```go
package main

import (
	"context"
	"fmt"
	"log"
	"time"

	tagcache "github.com/aminshamim/tagcache/sdk/go"
)

func main() {
	cache, err := tagcache.New("http://127.0.0.1:8888", tagcache.WithBasicAuth("admin", "password"))
	if err != nil {
		log.Fatal(err)
	}
	ctx := context.Background()

	err = cache.Set(ctx, "user:42", `{"name":"Ada"}`,
		tagcache.WithTags("users", "tenant:7"), tagcache.WithTTL(time.Minute))
	if err != nil {
		log.Fatal(err)
	}

	value, found, err := cache.Get(ctx, "user:42") // found is false when the key is missing
	fmt.Println(value, found, err)                 // {"name":"Ada"} true <nil>

	removed, err := cache.InvalidateTag(ctx, "tenant:7") // removes every key tagged tenant:7
	fmt.Println(removed, err)                            // 1 <nil>
}
```

A runnable version is in [`examples/quickstart`](examples/quickstart/main.go):
`go run ./examples/quickstart`.

## Creating a client

`tagcache.New(url, options...)` returns a `*Client`, or an error when the URL is not an
`http://` or `https://` URL. An empty URL means `tagcache.DefaultURL`
(`http://127.0.0.1:8888`); a trailing `/` is ignored.

| Option | Default | Meaning |
|---|---|---|
| `WithBasicAuth(username, password)` | none | Sent as HTTP Basic auth on every request. |
| `WithToken(token)` | none | Sent as `Authorization: Bearer <token>` instead of Basic auth. |
| `WithTimeout(d)` | 5 seconds | Per request, covering connect and read. Zero or less: no limit beyond the context's. |
| `WithHTTPClient(c)` | a new `http.Client` | Send requests through your own `*http.Client` (custom transport, proxy, TLS). |

A `Client` is safe for concurrent use and reuses connections: create one and share it.

## Methods

Every method takes a `context.Context` first and, except `Health`, returns an `error` last.
Values are strings and are never parsed: storing `"42"` returns `"42"`. Values must be valid
UTF-8, because they travel as JSON.

| Method | Returns |
|---|---|
| `Set(ctx, key, value, opts...)` | nothing |
| `Add(ctx, key, value, opts...)` | `bool`: `true` if stored, `false` if the key already existed |
| `Get(ctx, key)` | `(value string, found bool)`; `found` is `false` when missing |
| `GetEntry(ctx, key)` | `*Entry`: value, tags, remaining `TTLMs`, `CreatedMs`; `nil` when missing |
| `GetMany(ctx, keys)` | `map[string]string` with only the keys that exist |
| `Delete(ctx, key)` | `bool`: `true` if the key existed |
| `DeleteMany(ctx, keys)` | `int`: number removed |
| `Increment(ctx, key, by, opts...)` | `int64`: the new value (a missing key starts at `by`) |
| `Decrement(ctx, key, by, opts...)` | `int64`: the new value |
| `InvalidateTag(ctx, tag)` | `int`: number of keys removed |
| `InvalidateTags(ctx, tags, mode)` | `int`: `ModeAny` removes keys with at least one of the tags, `ModeAll` keys with every tag |
| `KeysByTag(ctx, tag, limit)` | `[]string`; `limit` 0 means no limit |
| `Search(ctx, Search{...})` | `[]Entry` without values |
| `Flush(ctx)` | `int`: number removed (removes **everything**) |
| `Stats(ctx)` | `*Stats` |
| `Health(ctx)` | `bool`: `false` when the server is unreachable, never an error |

`opts` are `WithTags(tags...)` and `WithTTL(d)`. The lifetime is sent as whole milliseconds,
rounded up to at least 1; leaving it out uses the server default (normally: never expires).
On `Increment` / `Decrement` they are only sent when given, and then replace the key's tags
and lifetime.

`Search` filters by `TagAny`, `TagAll`, `Prefix`, `Pattern` (glob) and `Limit`; set the
fields you need:

```go
users, err := cache.Search(ctx, tagcache.Search{Prefix: "user:", Limit: 100})
```

`Entry.TTLMs` is a `*int64` of milliseconds remaining, `nil` when the key never expires
(as a duration: `time.Duration(*entry.TTLMs) * time.Millisecond`). `Entry.CreatedMs` is Unix
time in milliseconds (`time.UnixMilli(entry.CreatedMs)`).

## Errors

A missing key is never an error. Every error a method returns is one of these:

| Error | Check with | When |
|---|---|---|
| `ErrUnauthorized` | `errors.Is(err, tagcache.ErrUnauthorized)` | HTTP 401. |
| `*InvalidRequestError` | `errors.As` | HTTP 400 or an `{"ok": false}` reply. `Code` is the server's reason (`key_too_long`, `value_too_large`, `too_many_tags`, `tag_too_long`, `out_of_memory`, ...). Also returned locally for an empty key (`empty_key`) and a value that is not valid UTF-8 (`invalid_utf8`). |
| `*ServerError` | `errors.As` | Any other non-2xx status. Has `Status` and `Body`. |
| `*ConnectionError` | `errors.As` | Could not connect, timed out, cancelled, or the reply was not the expected JSON. `Err` is the cause, so `errors.Is(err, context.DeadlineExceeded)` and `errors.Is(err, context.Canceled)` work too. |

```go
err := cache.Set(ctx, key, value)

var invalid *tagcache.InvalidRequestError
switch {
case err == nil:
case errors.Is(err, tagcache.ErrUnauthorized):
	// wrong credentials
case errors.As(err, &invalid) && invalid.Code == "value_too_large":
	// skip caching
default:
	return err
}
```

## Running the tests

`client_test.go` holds the conformance tests, which run against a live server
(`tagcache server`), and wire-format tests that need none. The conformance tests read
`TAGCACHE_URL` (default `http://127.0.0.1:8888`), `TAGCACHE_USERNAME` (`admin`) and
`TAGCACHE_PASSWORD` (`password`), only touch keys and tags starting with `sdktest:go:`,
clean up after themselves and never call `Flush`.

```bash
go test ./... -count=1
```

Without Go installed:

```bash
docker run --rm --network host -v "$PWD":/src -w /src golang:1.23 go test ./... -count=1
```

## Versioning

Go modules take their version from git tags rather than a manifest: releases of this module
are tagged `sdk/go/vX.Y.Z`, matching the server version.

## License

MIT
