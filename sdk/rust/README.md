# TagCache client for Rust

Async client for [TagCache](https://github.com/aminshamim/tagcache), an in-memory cache
server with tag-based invalidation. Built on `reqwest` and `tokio`; implements the shared
[client contract](../README.md).

## Install

Not on crates.io yet. Until it is, depend on the repository:

```toml
[dependencies]
tagcache-client = { git = "https://github.com/aminshamim/tagcache" }
```

Once published:

```toml
[dependencies]
tagcache-client = "1.0.8"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

Plain `http://` works out of the box. For `https://` URLs enable TLS:

```toml
tagcache-client = { version = "1.0.8", features = ["rustls"] }
```

## Quickstart

```rust
use std::time::Duration;
use tagcache_client::{SetOptions, TagCache};

#[tokio::main]
async fn main() -> tagcache_client::Result<()> {
    let cache = TagCache::builder()
        .url("http://127.0.0.1:8888")
        .basic_auth("admin", "password")
        .build()?;

    cache.set("greeting", "hello").await?;

    let options = SetOptions::new().tags(["users", "tenant:7"]).ttl(Duration::from_secs(60));
    cache.set_with("user:42", r#"{"name":"Ada"}"#, options).await?;

    cache.get("user:42").await?;             // Some("{\"name\":\"Ada\"}"), None when missing
    cache.invalidate_tag("tenant:7").await?; // removes every key tagged tenant:7
    Ok(())
}
```

A runnable version is in [`examples/quickstart.rs`](examples/quickstart.rs):
`cargo run --example quickstart`.

## Creating a client

| Builder method | Default | Meaning |
|---|---|---|
| `.url(url)` | `http://127.0.0.1:8888` | Base URL of the server. A trailing `/` is ignored. |
| `.basic_auth(username, password)` | none | Sent as HTTP Basic auth on every request. |
| `.token(token)` | none | Sent as `Authorization: Bearer <token>` instead of Basic auth. |
| `.timeout(duration)` | 5 seconds | Per request, covering connect and read. |

`TagCache::new(url)` is short for `TagCache::builder().url(url).build()`.
`TagCache` is `Clone`; clones are cheap and share one connection pool, so build one and
pass clones to your tasks.

## Methods

Every method is `async` and returns `tagcache_client::Result<T>` (except `health`).
Values are strings and are never parsed: storing `"42"` returns `"42"`.

| Method | Returns |
|---|---|
| `set(key, value)` | `()` |
| `set_with(key, value, SetOptions)` | `()` |
| `add(key, value)` / `add_with(key, value, SetOptions)` | `bool`: `true` if stored, `false` if the key already existed |
| `get(key)` | `Option<String>`: `None` when missing |
| `get_entry(key)` | `Option<Entry>`: value, tags, remaining `ttl_ms`, `created_ms` |
| `get_many(&keys)` | `HashMap<String, String>` with only the keys that exist |
| `delete(key)` | `bool`: `true` if the key existed |
| `delete_many(&keys)` | `u64`: number removed |
| `increment(key, by)` / `decrement(key, by)` | `i64`: the new value |
| `increment_with(key, by, SetOptions)` / `decrement_with(..)` | `i64`; also replaces the key's tags / lifetime |
| `invalidate_tag(tag)` | `u64`: number of keys removed |
| `invalidate_tags(&tags, Mode::Any \| Mode::All)` | `u64`: keys with at least one / with every tag removed |
| `keys_by_tag(tag, limit)` | `Vec<String>`; `limit` is `Option<usize>` |
| `search(Search { .. })` | `Vec<Entry>` without values |
| `flush()` | `u64`: number removed (removes **everything**) |
| `stats()` | `Stats` |
| `health()` | `bool`: `false` when the server is unreachable, never an error |

`SetOptions::new().tags([..]).ttl(Duration)` carries the optional tags and lifetime. The
lifetime is sent as whole milliseconds, rounded up to at least 1; leaving it out uses the
server default (normally: never expires).

`Search` filters by `tag_any`, `tag_all`, `prefix`, `pattern` (glob) and `limit`; set the
fields you need and leave the rest to `..Default::default()`:

```rust
let users = cache
    .search(Search { prefix: Some("user:".into()), limit: Some(100), ..Default::default() })
    .await?;
```

## Errors

A missing key is never an error. Everything else is a `tagcache_client::Error`:

| Variant | When |
|---|---|
| `Unauthorized` | HTTP 401. |
| `InvalidRequest { code }` | HTTP 400 or an `{"ok": false}` reply; `code` is the server's reason (`key_too_long`, `value_too_large`, `too_many_tags`, ...). Also raised locally for an empty key (`empty_key`) and a malformed URL (`invalid_url`). |
| `Server { status, body }` | Any other non-2xx status. |
| `Connection(message)` | Could not connect, timed out, or the reply was not the expected JSON. |

```rust
use tagcache_client::Error;

match cache.set(&key, &value).await {
    Ok(()) => {}
    Err(Error::InvalidRequest { code }) if code == "value_too_large" => { /* skip caching */ }
    Err(error) => return Err(error),
}
```

## Running the tests

The tests are conformance tests against a running server (`tagcache server`). They read
`TAGCACHE_URL` (default `http://127.0.0.1:8888`), `TAGCACHE_USERNAME` (`admin`) and
`TAGCACHE_PASSWORD` (`password`), only touch keys and tags starting with `sdktest:rust:`,
and never call `flush()`.

```bash
cargo test
```

## License

MIT
