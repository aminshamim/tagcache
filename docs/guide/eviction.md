# Memory limit and eviction

By default TagCache stores everything it is given. Set `cache.max_memory_mb` to cap it; when a write would go over the limit, TagCache makes room according to `cache.eviction_policy`:

| Policy | At the limit |
|---|---|
| `allkeys-lru` (default) | Removes the least recently used key |
| `allkeys-lfu` | Removes the least frequently used key |
| `allkeys-random` | Removes any key |
| `volatile-lru`, `volatile-lfu`, `volatile-random` | As above, but only among keys that have a TTL |
| `volatile-ttl` | Removes the key closest to expiring |
| `noeviction` | Refuses the write: `out_of_memory` over HTTP/TCP, `OOM ...` on the Redis port |

The names and behaviour match Redis' `maxmemory-policy`. As in Redis the choice is approximate: five random keys are sampled and the best candidate among them is removed. A `volatile-*` policy refuses writes when it finds no key with a TTL to remove.

The limit counts each key's text, its value and its tags, plus about 160 bytes per key and 48 bytes per tag for bookkeeping. Allocator overhead is not counted, so the process uses somewhat more memory than the limit; leave headroom.

Both settings can be changed without a restart:

```bash
# Admin panel: Settings > Memory limit
# HTTP (also saved to the config file)
curl -u admin:password -X PUT localhost:8888/config/eviction \
  -H 'content-type: application/json' -d '{"max_memory_mb": 512, "policy": "allkeys-lfu"}'
curl -u admin:password localhost:8888/config/eviction
# Redis clients (until restart)
redis-cli -a password CONFIG SET maxmemory 512mb
redis-cli -a password CONFIG SET maxmemory-policy allkeys-lfu
```

`/stats` reports `used_memory`, `max_memory`, `eviction_policy` and `evictions`; `INFO` reports `used_memory`, `maxmemory`, `maxmemory_policy` and `evicted_keys`.
