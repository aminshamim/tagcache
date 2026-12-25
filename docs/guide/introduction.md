# What is TagCache?

TagCache is an in-memory cache server. You store a value under a key, optionally with a time to live,
and read it back later, as with Redis or Memcached. What it adds is **tags**: every key can carry
any number of labels, and one call removes all the keys that share a label.

## The problem tags solve

Suppose you cache a product page, a search result and a recommendation list, and all three contain
product 42. When product 42 changes, all three are stale. With a plain key-value cache you have to
remember every key that mentioned the product and delete each one. With tags you store each entry
with the tag `product:42` and later say "invalidate `product:42`".

```bash
tagcache put page:/p/42      "<html>…"  --tags product:42,category:shoes
tagcache put search:red-shoes "[42, 77]" --tags product:42,product:77
tagcache flush tag product:42           # both entries are removed
```

You can also invalidate several tags at once, matching keys that have **any** of them or only keys
that have **all** of them.

## What is in the box

| | |
|---|---|
| **Three ways to connect** | A JSON [HTTP API](../reference/http-api.md) on port 8888, a tab-delimited [TCP protocol](../reference/tcp-protocol.md) on port 1984, and the [Redis protocol](../reference/redis.md) on port 6379 |
| **Atomic operations** | Add-if-absent, increment and decrement |
| **Expiry** | A time to live per key, in milliseconds |
| **Memory limit** | An optional limit with [eight eviction policies](eviction.md) |
| **Clustering** | [Sharding over several nodes](clustering.md), usable from Redis Cluster clients |
| **Client libraries** | [Ten languages](../sdk/index.md) with one shared API |
| **AI agents** | A built-in [MCP server](mcp.md) |
| **Dashboard** | A [web dashboard](dashboard.md) served by the server itself |
| **Command line** | The same binary is a [client](../reference/cli.md) and a benchmark tool |

## When it fits, and when it does not

TagCache is a cache: everything lives in memory and is gone when the server stops. Use it for data
you can rebuild, such as rendered pages, query results, sessions you can afford to lose, and rate
counters.

It is not a database and not a full Redis replacement:

- **No persistence.** Nothing is written to disk.
- **No replicas.** A cluster spreads keys over nodes but keeps one copy of each, so a node that goes down takes its keys with it.
- **Strings only on the Redis port.** Lists, hashes, sets, pub/sub and scripts are not implemented.
- **Text values.** Keys and values are UTF-8 text; encode binary data (for example as Base64).
- **No TLS.** Run it on a private network or behind a TLS proxy.

The full list is in [Tuning and limitations](limitations.md).

## Next

- [Getting started](getting-started.md): run a server and store your first tagged keys.
- [Installation](installation.md): every way to install it.
- [Benchmarks](../benchmarks.md): how it compares with Redis, Dragonfly, Valkey and others.
