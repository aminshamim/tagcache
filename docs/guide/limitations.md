# Tuning and limitations

## Performance tuning
- Increase `NUM_SHARDS` to reduce contention (power of 2 often helps hash distribution)
- Use `RUSTFLAGS="-C target-cpu=native"` for maximum local CPU optimizations
- Pin process / adjust OS networking (e.g. `ulimit -n`, TCP backlog) for very high concurrency
- Reduce JSON overhead by preferring the TCP or Redis protocol in latency-sensitive paths
- Pipeline commands on the TCP and Redis ports: the server answers a batch with a single write
- `/keys`, `/search` without tags, Redis `KEYS`/`SCAN` and each sweep scan the whole cache; avoid calling them in hot paths on large caches


## Limitations
- No persistence (in-memory only)
- The memory limit counts keys, values, tags and a per-key estimate, not the whole process: leave headroom (see [Memory limit and eviction](../guide/eviction.md))
- Clustering is sharding only: no replicas, no failover, and the node list is fixed at start (see [Clustering](../guide/clustering.md))
- In a cluster, requests that reach the wrong node are forwarded at a fraction of direct speed; use a Redis Cluster client for full throughput
- Keys and values are UTF-8 text; there is no binary protocol or compression
- Authentication on the native TCP protocol is off by default (`security.tcp_require_auth`), and no listener offers TLS (use a private network or a TLS proxy)
- Redis compatibility covers string commands only (see [Redis Compatibility](../reference/redis.md))
- `security.rate_limit_per_minute` and `security.allowed_ips` are not enforced yet
- Tag cardinality not bounded (monitor memory usage with many distinct tags)

