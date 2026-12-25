# TagCache for Mojo

Client for [TagCache](https://github.com/aminshamim/tagcache), the in-memory cache with
tag-based invalidation.

**Design, stated plainly:** this is a typed Mojo API over the Python client. Mojo's standard
library has no HTTP client, so the `tagcache` Mojo package calls the reference Python client
([`sdk/python`](../python)) through Mojo's Python interoperability. Your code only sees Mojo
types (`String`, `Int`, `Bool`, `Optional`, `List`, `Dict`, the `Entry` and `Stats` structs,
`TagCacheError`), never a `PythonObject`, and the protocol has a single implementation, so
behaviour matches the Python client exactly.

## Requirements

- Mojo **1.3.0** (the version this was built and tested with; Mojo changes quickly and other
  versions may need adjustments).
- A Python 3.9+ interpreter that Mojo can use, with the Python `tagcache` package importable.
  It has no dependencies of its own.

## Install

The package is the [`tagcache/`](tagcache) folder. Clone the TagCache repository and point
Mojo at `sdk/mojo` with `-I`, and Python at the Python client:

```bash
uv venv && source .venv/bin/activate
uv pip install mojo==1.3.0
export PYTHONPATH=/path/to/tagcache/sdk/python/src   # or: pip install /path/to/tagcache/sdk/python
mojo run -I /path/to/tagcache/sdk/mojo your_program.mojo
```

To ship one file instead of the folder: `mojo precompile tagcache -o tagcache.mojoc`, then
`-I` the folder holding `tagcache.mojoc`. A binary made with `mojo build` still needs Python
and the Python `tagcache` package at run time.

## Quickstart

```mojo
from tagcache import TagCache

def main() raises:
    var cache = TagCache("http://127.0.0.1:8888", username="admin", password="password")

    cache.set("user:42", '{"name":"Ada"}', tags=["users", "tenant:7"], ttl=60.0)
    print(cache.get("user:42").value())      # {"name":"Ada"}  (get returns None when missing)
    print(cache.invalidate_tag("tenant:7"))  # 1: removes every key tagged tenant:7
```

A runnable version is in [`examples/quickstart.mojo`](examples/quickstart.mojo):

```bash
cd sdk/mojo
PYTHONPATH=../python/src mojo run -I . examples/quickstart.mojo
```

## Creating a client

```mojo
TagCache(url, username=…, password=…, token=…, timeout=…)
```

| Option | Default | Meaning |
|---|---|---|
| `url` | `"http://127.0.0.1:8888"` | Base URL of the server. A trailing `/` is ignored. |
| `username`, `password` | `None` | Sent as HTTP Basic auth on every request. |
| `token` | `None` | Sent as `Authorization: Bearer <token>` instead of Basic auth when given. |
| `timeout` | `5.0` | Seconds allowed per request. |

The constructor makes no request. It raises a plain `Error` when the Python `tagcache` package
cannot be imported or `url` is malformed. The client reuses its connection.

## Methods

Values are strings, stored and returned unchanged; encoding objects is up to you.
`ttl` is a `Float64` number of seconds (write `60.0`, not `60`); `None` means the server
default, normally "never expires". Every method except `health` is `raises TagCacheError`.

| Method | Returns |
|---|---|
| `set(key, value, tags=[], ttl=None)` | nothing |
| `add(key, value, tags=[], ttl=None)` | `Bool`: `True` if stored, `False` if the key already existed |
| `get(key)` | `Optional[String]`: the value, `None` when missing |
| `get_entry(key)` | `Optional[Entry]`: value, tags, remaining lifetime and creation time |
| `get_many(keys)` | `Dict[String, String]` with only the keys that exist |
| `delete(key)` | `Bool`: `True` if the key existed |
| `delete_many(keys)` | `Int`: number removed |
| `increment(key, by=1, tags=[], ttl=None)` | `Int`: the new value. A non-empty `tags` / a given `ttl` replace the key's |
| `decrement(key, by=1, tags=[], ttl=None)` | `Int`: the new value |
| `invalidate_tag(tag)` | `Int`: number of keys removed |
| `invalidate_tags(tags, mode="any")` | `Int`: number removed. `"any"` = keys with at least one of the tags, `"all"` = keys with every tag |
| `keys_by_tag(tag, limit=None)` | `List[String]`: key names |
| `search(tag_any=[], tag_all=[], prefix=None, pattern=None, limit=None)` | `List[Entry]` without values. Keyword arguments only, all optional |
| `flush()` | `Int`: number removed. Empties the whole server |
| `stats()` | `Stats` |
| `health()` | `Bool`: `True` when the server answers; `False` (never an error) when it cannot be reached |

**`Entry`**: `key: String`, `value: Optional[String]` (`None` in `search` results),
`tags: List[String]`, `ttl_ms: Optional[Int]` (time remaining; `None` = never expires),
`created_ms: Optional[Int]` (Unix time in milliseconds).

**`Stats`**: `hits`, `misses`, `puts`, `invalidations`, `items`, `bytes`, `tags`, `evictions`,
`used_memory`, `max_memory` (`Int`), `hit_ratio` (`Float64`), `eviction_policy` (`String`).

`Optional` values are read with `.value()` after checking them (`if found:` or
`found is None`). `Entry` is not implicitly copyable, so keep one with
`cache.get_entry(key).value().copy()`.

### Where Mojo differs from the other clients

- `ttl` takes a `Float64`; Mojo does not convert the integer literal `60` to `Optional[Float64]`.
- In `increment` / `decrement` and `search`, an empty tag list means "not given" (Mojo cannot
  build an `Optional[List[String]]` from a list literal). So `increment` cannot clear a key's
  tags; use `set` for that.
- The error is one struct with a `kind` field rather than one type per kind (below).

## Errors

Methods raise one typed error, `TagCacheError`, with fields `kind`, `message` and `status`.
It prints as `<kind>: <message>`.

| `kind` | When |
|---|---|
| `"Unauthorized"` | HTTP 401. |
| `"InvalidRequest"` | The server refused the request; `message` is its reason code (`key_too_long`, `value_too_large`, `too_many_tags`, …). Also an empty key (`empty_key`) or a `mode` other than `"any"` / `"all"`. |
| `"Server"` | Any other HTTP error; `status` holds the status code. |
| `"Connection"` | Could not connect, timed out, or the reply could not be understood. |

A missing key is never an error: `get` returns `None`, `delete` returns `False`.

```mojo
from tagcache import TagCache, TagCacheError

def main() raises:
    var cache = TagCache(username="admin", password="password")
    try:
        cache.set("k" * 2000, "x")
    except TagCacheError as error:
        print(error.kind, error.message)  # InvalidRequest key_too_long
```

In a function declared with a bare `raises`, an unhandled `TagCacheError` becomes a plain
`Error` whose message starts with the kind (`InvalidRequest: key_too_long`).

## Running the tests

The tests need a running TagCache server and read `TAGCACHE_URL`, `TAGCACHE_USERNAME` and
`TAGCACHE_PASSWORD` (defaults `http://127.0.0.1:8888`, `admin`, `password`). Mojo 1.3.0 has
no `mojo test` command; the test file is a program that runs a `std.testing.TestSuite` and
exits non-zero when a test fails:

```bash
cd sdk/mojo
PYTHONPATH=../python/src mojo run -I . tests/test_conformance.mojo
```

They only touch keys and tags starting with `sdktest:mojo:`, remove them afterwards, and
never call `flush()`.

Version 1.0.8, matching the server. MIT licensed, like the rest of TagCache.
