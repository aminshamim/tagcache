# HTTP JSON API

The HTTP interface is JSON-based and ideal for web applications. Base URL: `http://host:8888`.

Every endpoint except `/health` needs credentials. The examples use curl's `-u`:
```bash
AUTH="-u admin:password"
```

Conventions:
- A missing key is **not** an HTTP error: lookups answer `200` with `{"error":"not_found"}`.
- Wrong or missing credentials answer `401` with `{"error":"unauthorized"}`.
- A write that breaks a `[cache]` limit answers `400` with `{"ok":false,"error":"<code>"}` where the code is `empty_key`, `key_too_long`, `value_too_large`, `too_many_tags` or `tag_too_long`.
- TTLs are given as `ttl_ms` (milliseconds) or `ttl_seconds`; without either, `cache.default_ttl_seconds` applies.

## Endpoint Overview

| Method & Path | Purpose |
|---------------|---------|
| `POST /put` | Store / overwrite a value |
| `POST /add` | Store only if the key does not exist |
| `POST /incr`, `POST /decr` | Atomic counters |
| `GET /get/:key` | Read a value |
| `GET /keys-by-tag?tag=T&limit=N` | Keys carrying a tag |
| `POST /invalidate-key`, `POST /invalidate-tag` | Remove one key / all keys of one tag |
| `POST /invalidate/keys`, `POST /invalidate/tags` | Remove many keys / keys by several tags |
| `POST /flush` | Remove everything |
| `GET /keys/:key`, `PUT /keys/:key`, `DELETE /keys/:key` | REST-style access with metadata |
| `GET /keys` | List all keys with metadata |
| `POST /keys/bulk/get`, `POST /keys/bulk/delete` | Bulk read / delete |
| `POST /search` | Find keys by tags or key prefix |
| `GET /stats` | Cache statistics |
| `POST /auth/login`, `/auth/rotate`, `/auth/change_password`, `/auth/reset` | Credentials and tokens |
| `GET /health` | Liveness check (no auth) |
| `GET /system` | Host CPU and memory |
| `GET /cluster` | Cluster nodes and their status (`{"enabled":false}` on a single server) |

## POST /put
Store/update a value. `tags` is optional.
```bash
curl $AUTH -X POST http://127.0.0.1:8888/put \
  -H 'Content-Type: application/json' \
  -d '{"key":"user:42","value":"hello","tags":["users","trial"],"ttl_ms":60000}'
```
Response:
```json
{"ok":true,"ttl_ms":60000}
```

## POST /add
Atomically add a value (fails if key already exists).
```bash
curl $AUTH -X POST http://127.0.0.1:8888/add \
  -H 'Content-Type: application/json' \
  -d '{"key":"counter:new","value":"100","tags":["counters"],"ttl_ms":3600000}'
```
Response (success):
```json
{"ok":true,"added":true,"ttl_ms":3600000}
```
Response (key exists): `added` is `false`; `ttl_ms` echoes the request.
```json
{"ok":true,"added":false,"ttl_ms":3600000}
```

## POST /incr
Atomically increment a numeric value. Creates key with increment amount if it doesn't exist. `by` defaults to 1.
```bash
curl $AUTH -X POST http://127.0.0.1:8888/incr \
  -H 'Content-Type: application/json' \
  -d '{"key":"page_views","by":1,"tags":["metrics"],"ttl_ms":86400000}'
```
Response (success):
```json
{"ok":true,"value":42,"ttl_ms":86400000}
```
Response (error - not numeric):
```json
{"ok":false,"error":"value is not an integer"}
```
Notes:
- `tags`, when given, replace the key's tags; `ttl_ms`, when given, replaces its TTL.
- Every increment/decrement restarts the key's TTL clock (a counter that keeps being hit does not expire). For a fixed window, use the Redis port, where `INCR` keeps the remaining TTL.

## POST /decr
Atomically decrement a numeric value. Creates key with negative decrement amount if it doesn't exist.
```bash
curl $AUTH -X POST http://127.0.0.1:8888/decr \
  -H 'Content-Type: application/json' \
  -d '{"key":"remaining_quota","by":5,"tags":["quotas","user:123"],"ttl_ms":3600000}'
```
Response (success):
```json
{"ok":true,"value":95,"ttl_ms":3600000}
```
Response (error):
```json
{"ok":false,"error":"integer overflow"}
```

## GET /get/:key
```bash
curl $AUTH http://127.0.0.1:8888/get/user:42
```
Response (hit):
```json
{"value":"hello"}
```
Response (miss):
```json
{"error":"not_found"}
```

## GET /keys-by-tag?tag=TAG&limit=N
```bash
curl $AUTH 'http://127.0.0.1:8888/keys-by-tag?tag=users&limit=50'
```
Response:
```json
{"keys":["user:42", "user:7"]}
```

## POST /invalidate-key
```bash
curl $AUTH -X POST http://127.0.0.1:8888/invalidate-key \
  -H 'Content-Type: application/json' \
  -d '{"key":"user:42"}'
```
Response: `{"success":true,"count":null}` (`success` is `false` if the key did not exist)

## POST /invalidate-tag
```bash
curl $AUTH -X POST http://127.0.0.1:8888/invalidate-tag \
  -H 'Content-Type: application/json' \
  -d '{"tag":"trial"}'
```
Response: `{"success":true,"count":<removed>}`

## POST /invalidate/tags
Remove keys by several tags. `mode` is `"any"` (default: keys with at least one of the tags) or `"all"` (keys with every tag).
```bash
curl $AUTH -X POST http://127.0.0.1:8888/invalidate/tags \
  -H 'Content-Type: application/json' \
  -d '{"tags":["users","trial"],"mode":"all"}'
```
Response: `{"success":true,"count":<removed>}`

## POST /invalidate/keys and POST /keys/bulk/delete
```bash
curl $AUTH -X POST http://127.0.0.1:8888/invalidate/keys \
  -H 'Content-Type: application/json' \
  -d '{"keys":["user:42","user:7"]}'
```
Response: `{"success":true,"count":<removed>}`

## POST /flush
Remove every entry.
```bash
curl $AUTH -X POST http://127.0.0.1:8888/flush
```
Response: `{"success":true,"count":<removed>}`

## GET / PUT / DELETE /keys/:key
REST-style access. Values that are valid JSON are returned as JSON, anything else as a string. These reads do not count as hits or misses.
```bash
# Store (value may be any JSON; tags and ttl_ms are optional)
curl $AUTH -X PUT http://127.0.0.1:8888/keys/user:42 \
  -H 'Content-Type: application/json' \
  -d '{"value":{"name":"Ada"},"tags":["users"],"ttl_ms":60000}'
# -> {"ok":true,"ttl_ms":60000}

# Read with metadata (ttl_ms = time remaining, null = no expiry)
curl $AUTH http://127.0.0.1:8888/keys/user:42
# -> {"key":"user:42","value":{"name":"Ada"},"ttl_ms":59873,"tags":["users"],"created_ms":1766650000000}

# Delete
curl $AUTH -X DELETE http://127.0.0.1:8888/keys/user:42
# -> {"ok":true,"deleted":1}
```

Add `?raw=true` to the read to get the value exactly as it was stored, always as a string (`"42"` stays `"42"` instead of becoming the number `42`). `POST /keys/bulk/get` accepts `"raw": true` in its body for the same purpose. The client libraries use this.

## GET /keys
All keys with metadata, newest first.
```json
{"keys":[{"key":"user:42","size":14,"ttl":59873,"tags":["users"],"created_ms":1766650000000}]}
```

## POST /keys/bulk/get
```bash
curl $AUTH -X POST http://127.0.0.1:8888/keys/bulk/get \
  -H 'Content-Type: application/json' \
  -d '{"keys":["user:42","missing"]}'
```
Response (missing keys are left out):
```json
{"items":[{"key":"user:42","value":{"name":"Ada"},"ttl_ms":59873,"tags":["users"],"created_ms":1766650000000}]}
```

## POST /search
Body fields, all optional: `tag_all` (keys with every tag), `tag_any` (keys with at least one tag), `q` (key prefix), `pattern` (glob over keys with `*` and `?`, e.g. `user:*:profile`), `limit` (default 100). The first of `tag_all`, `tag_any`, `q` that is present decides the search; an empty body lists the newest keys.
```bash
curl $AUTH -X POST http://127.0.0.1:8888/search \
  -H 'Content-Type: application/json' \
  -d '{"q":"user:","limit":50}'
```
Response:
```json
{"keys":[{"key":"user:42","ttl_ms":59873,"tags":["users"],"created_ms":1766650000000}]}
```

## GET /stats
```bash
curl $AUTH http://127.0.0.1:8888/stats
```
Response:
```json
{
  "hits": 10,
  "misses": 2,
  "puts": 12,
  "invalidations": 1,
  "hit_ratio": 0.8333,
  "items": 2500,
  "bytes": 1827364,
  "tags": 37,
  "shard_count": 16,
  "shard_items": [160, 151, "..."],
  "shard_bytes": [116232, 110871, "..."]
}
```
`bytes` is the size of the stored keys, values and tags, with a small allowance per tag (not process memory). `items` can briefly include expired entries that the sweeper has not removed yet.

## Auth endpoints
| Endpoint | Body | Response |
|----------|------|----------|
| `POST /auth/login` (no auth header needed) | `{"username":"..","password":".."}` | `{"token":"..","expires_in":3600}` or `401` |
| `POST /auth/change_password` | `{"new_password":".."}` | `{"success":true}` |
| `POST /auth/rotate` | - | `{"ok":true,"username":"..","password":".."}` (new random credentials) |
| `POST /auth/reset` | - | `{"success":true}` (back to `admin` / `password`) |

All three changes apply immediately, are written to the configuration file and invalidate existing tokens.

## GET /health and GET /system
```bash
curl http://127.0.0.1:8888/health
# -> {"status":"ok","time":"2025-01-01T00:00:00+00:00"}
curl $AUTH http://127.0.0.1:8888/system
# -> {"cpu_cores":[...],"core_count":8,"global_cpu_usage":3.1,"total_memory":...,"used_memory":...,"timestamp":"..."}
```

