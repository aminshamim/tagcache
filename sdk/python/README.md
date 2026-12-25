# TagCache for Python

Client for [TagCache](https://github.com/aminshamim/tagcache), the in-memory cache with tag-based
invalidation. Standard library only, Python 3.9+, typed.

## Install

Not on PyPI yet. Install from a checkout of the repository. (When published it will be `tagcache-client`;
the package called `tagcache` on PyPI is an unrelated project. Do not install that one.)

```bash
pip install ./sdk/python
```

## Quickstart

```python
import json
from tagcache import TagCache

cache = TagCache("http://127.0.0.1:8888", username="admin", password="password")

cache.set("user:1", json.dumps({"name": "Ada"}), tags=["users", "team:blue"], ttl=60)
cache.get("user:1")                 # '{"name": "Ada"}'   (None when missing)
cache.invalidate_tag("team:blue")   # 1: every key tagged team:blue is gone
```

Values are strings, returned exactly as stored. Serialise objects yourself (`json.dumps`).
`ttl` is in seconds; leave it out for the server default (normally: never expires).

## Client

```python
TagCache(url="http://127.0.0.1:8888", *, username=None, password=None, token=None, timeout=5.0)
```

`token` is sent as a bearer token instead of the username and password. `timeout` is seconds per
request. One client can be shared between threads; each thread keeps its own kept-alive connection.
`close()` (or `with TagCache(...) as cache:`) closes the calling thread's connection.

| Method | Returns |
|---|---|
| `set(key, value, tags=(), ttl=None)` | `None` |
| `add(key, value, tags=(), ttl=None)` | `True` if stored, `False` if the key already existed |
| `get(key)` | the value, or `None` |
| `get_entry(key)` | `Entry(key, value, tags, ttl_ms, created_ms)`, or `None` |
| `get_many(keys)` | `dict` of key → value for the keys that exist |
| `delete(key)` | `True` if the key existed |
| `delete_many(keys)` | number removed |
| `increment(key, by=1, tags=None, ttl=None)` | the new integer value |
| `decrement(key, by=1, tags=None, ttl=None)` | the new integer value |
| `invalidate_tag(tag)` | number of keys removed |
| `invalidate_tags(tags, mode="any")` | number removed; `"any"` = keys with at least one tag, `"all"` = keys with every tag |
| `keys_by_tag(tag, limit=None)` | list of key names |
| `search(*, tag_any=None, tag_all=None, prefix=None, pattern=None, limit=None)` | list of `Entry` without values |
| `flush()` | number removed (everything) |
| `stats()` | `Stats` (hits, misses, items, used_memory, hit_ratio, ...) |
| `health()` | `True` if the server is up; never raises for an unreachable server |

## Errors

Every error derives from `tagcache.TagCacheError`. A missing key is not an error.

| Exception | When |
|---|---|
| `UnauthorizedError` | wrong or missing credentials |
| `InvalidRequestError` | the server refused the request; `.code` says why (`key_too_long`, `value_too_large`, `out_of_memory`, ...) |
| `ServerError` | any other HTTP error; `.status` has the code |
| `ConnectionError` | cannot connect, timed out, or the reply was not JSON |

```python
from tagcache import TagCacheError, InvalidRequestError

try:
    cache.set(key, value)
except InvalidRequestError as error:
    print("refused:", error.code)
except TagCacheError:
    pass  # the cache is down: carry on without it
```

## Tests

The tests need a running TagCache server (`TAGCACHE_URL`, `TAGCACHE_USERNAME`, `TAGCACHE_PASSWORD`;
defaults `http://127.0.0.1:8888`, `admin`, `password`). They only touch keys starting with
`sdktest:python:`.

```bash
cd sdk/python
PYTHONPATH=src python -m unittest discover -s tests
```

The behaviour shared by every TagCache client is described in [`../README.md`](../README.md).
