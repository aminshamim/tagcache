# Getting started

This page takes you from nothing to a running server with tagged keys in a few minutes.

## 1. Install and start the server

```bash
brew install aminshamim/tap/tagcache     # macOS or Linux
tagcache server
```

No Homebrew? Use Docker, a `.deb` or `.rpm` package, the Alpine build, or a plain download: see [Installation](installation.md).

The server now listens on three ports:

| Port | Protocol | Use it for |
|---|---|---|
| 8888 | HTTP JSON API and the dashboard | Web applications, the client libraries, `curl` |
| 1984 | TagCache TCP protocol | The lowest overhead from your own code |
| 6379 | Redis protocol | Existing Redis clients |

The default username is `admin` and the default password is `password`.
[Change them](authentication.md) before the server is reachable by anyone else.

## 2. Store and read a value

::: code-group

```bash [Command line]
export TAGCACHE_USERNAME=admin TAGCACHE_PASSWORD=password

tagcache put user:1 '{"name":"Ada"}' --tags users,team:blue --ttl-ms 60000
tagcache get key user:1
```

```bash [HTTP]
curl -u admin:password -X POST http://localhost:8888/put \
  -H 'content-type: application/json' \
  -d '{"key":"user:1","value":"{\"name\":\"Ada\"}","tags":["users","team:blue"],"ttl_ms":60000}'
# {"ok":true,"ttl_ms":60000}

curl -u admin:password http://localhost:8888/get/user:1
# {"value":"{\"name\":\"Ada\"}"}
```

```bash [Redis client]
redis-cli -a password set user:1 '{"name":"Ada"}' PX 60000
redis-cli -a password get user:1
```

:::

`ttl_ms` is the time to live in milliseconds. Leave it out and the key stays until you remove it
(or until the [memory limit](eviction.md) evicts it).

## 3. Invalidate by tag

```bash
curl -u admin:password 'http://localhost:8888/keys-by-tag?tag=team:blue'
# {"keys":["user:1"]}

curl -u admin:password -X POST http://localhost:8888/invalidate-tag \
  -H 'content-type: application/json' -d '{"tag":"team:blue"}'
# {"success":true,"count":1}

curl -u admin:password http://localhost:8888/get/user:1
# {"error":"not_found"}
```

Every key tagged `team:blue` is gone, and nothing else was touched. That is the whole idea.

## 4. Open the dashboard

Go to <http://localhost:8888> and sign in with username `admin` and password `password` (the defaults).
The [dashboard guide](dashboard.md) shows what each page does.

![The dashboard's overview page](/img/overview.png)

## 5. Use it from your application

Pick the [client library](../sdk/index.md) for your language. They all share the same methods; in Python:

```python
from tagcache import TagCache

cache = TagCache("http://127.0.0.1:8888", username="admin", password="password")
cache.set("user:1", '{"name": "Ada"}', tags=["users", "team:blue"], ttl=60)
cache.get("user:1")                # '{"name": "Ada"}', or None when missing
cache.invalidate_tag("team:blue")  # 1
```

Already using Redis? Point your Redis client at port 6379 and read [Redis compatibility](../reference/redis.md)
for what is and is not supported.

## Where next

- [Configuration](configuration.md): the config file, environment variables and ports.
- [Authentication and security](authentication.md): passwords, tokens, and what each port checks.
- [Memory limit and eviction](eviction.md): keep the cache inside a memory budget.
- [Clustering](clustering.md): run several nodes as one cache.
- [HTTP JSON API](../reference/http-api.md): every endpoint.
