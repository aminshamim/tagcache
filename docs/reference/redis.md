# Redis compatibility

TagCache speaks the Redis protocol (RESP2) on port 6379 (`server.redis_port`, `REDIS_PORT`; `0` disables it). Redis clients and tools such as `redis-cli` and `redis-benchmark` can connect without changes, as long as the application only uses **string commands**.

```bash
redis-cli -a password            # AUTH <password>; AUTH <username> <password> also works
127.0.0.1:6379> SET session:1 "data" EX 3600
OK
127.0.0.1:6379> GET session:1
"data"
127.0.0.1:6379> INCR page_views
(integer) 1
127.0.0.1:6379> TTL session:1
(integer) 3600
```

Client configuration is the usual Redis one: host, port 6379, the TagCache password, database `0`.

## Supported commands

| Group | Commands |
|-------|----------|
| Connection | `AUTH`, `HELLO` (protocol 2), `PING`, `ECHO`, `SELECT 0`, `QUIT`, `CLIENT ...` (accepted), `COMMAND` (empty reply) |
| Strings | `GET`, `SET` (options `EX`, `PX`, `NX`, `XX`), `SETNX`, `SETEX`, `PSETEX`, `MGET`, `MSET`, `GETDEL`, `STRLEN` |
| Counters | `INCR`, `DECR`, `INCRBY`, `DECRBY` (the remaining TTL is kept, as in Redis) |
| Keys | `DEL`, `UNLINK`, `EXISTS`, `EXPIRE`, `PEXPIRE`, `TTL`, `PTTL`, `PERSIST`, `TYPE`, `KEYS`, `SCAN` |
| Server | `DBSIZE`, `INFO`, `FLUSHDB`, `FLUSHALL` |
| TagCache tags | `TC.TAG key tag [tag ...]` (set a key's tags), `TC.INVTAG tag [tag ...]` (remove keys with any of the tags), `TC.KEYS tag` |

## Differences from Redis - read before switching

- **Strings only.** Lists, hashes, sets, sorted sets, streams, pub/sub, transactions (`MULTI`), Lua scripts and blocking commands are not implemented; they answer `ERR unknown command`. Libraries that rely on them (for example queue systems, or cache *tagging* features built on Redis sets) will not work.
- **UTF-8 text only.** Binary values (compressed data, igbinary/msgpack/pickle output) are rejected. JSON and other text-only serialized data are fine.
- **Size limits apply**: keys up to `max_key_length` (1024 bytes), values up to `max_value_length` (1 MB) by default.
- **No persistence or replication**: a restart empties the cache.
- **One database**: only `SELECT 0`.
- **RESP2 only**: `HELLO 3` answers `NOPROTO`, which clients treat as "use RESP2".
- `SET` does not support `KEEPTTL`, `GET`, `EXAT` or `PXAT`. `KEYS`/`SCAN` patterns support `*`, `?` and `\` escapes but not `[...]` classes, and `SCAN` returns everything in one page.
- `INFO` reports `redis_version:7.0.0` so client libraries that check the version keep working.
- All ports share one keyspace: a key written with Redis `SET` is readable with HTTP `/get` and TCP `GET`, and can be tagged with `TC.TAG`.

