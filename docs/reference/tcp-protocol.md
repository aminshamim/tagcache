# TCP protocol

Line-based, tab-delimited text protocol on port 1984. One command per line. Fields separated by `\t` (TAB). Newline terminates command. Command names are case-insensitive.

> ⚠️ Authentication on this port is **off by default**. Turn it on with `security.tcp_require_auth = true` (or `TCP_REQUIRE_AUTH=true`), or only expose the port to trusted networks.

## TCP authentication (optional)
With `security.tcp_require_auth = true`, the first command on every connection must be:
```
AUTH <password>
AUTH <username> <password>
```
The reply is `OK` or `ERR invalid_credentials`; any other command before a successful `AUTH` answers `ERR unauthorized`. The credentials are the same ones the HTTP API uses.

Authentication is checked once per connection, not per command, so it does not slow down requests (measured: within run-to-run noise of the unauthenticated port). When the option is off, `AUTH` is accepted and ignored, so clients may always send it.

Clients: the PHP SDK sends `AUTH` automatically when `auth.password` (or `TAGCACHE_PASSWORD`) is set; the PHP extension when the `username` / `password` options are given to `tagcache_create()` / `TagCache::create()`; `bench_tcp` with `--password`.

Commands:
```
PUT <key> <ttl_ms|-> <tag1,tag2|-> <value>
ADD <key> <ttl_ms|-> <tag1,tag2|-> <value>
INCR <key> [by] [ttl_ms|-] [tag1,tag2|-]
DECR <key> [by] [ttl_ms|-] [tag1,tag2|-]
GET <key>
DEL <key>
INV_TAG <tag>
INV_TAGS_ANY <tag1,tag2,...>
INV_TAGS_ALL <tag1,tag2,...>
INV_KEYS <key1,key2,...>
KEYS_BY_TAG <tag>   (alias: KEYS <tag>)
STATS
FLUSH
```
Responses (one line):
```
PUT           OK
ADD           ADDED | EXISTS
INCR / DECR   VALUE <number>
GET           VALUE <value> | NF
DEL           DEL ok | DEL nf
INV_TAG       INV_TAG <count>
INV_TAGS_ANY  INV_TAGS_ANY <count>
INV_TAGS_ALL  INV_TAGS_ALL <count>
INV_KEYS      INV_KEYS <count>
KEYS_BY_TAG   KEYS <k1,k2,...>
STATS         STATS <hits> <misses> <puts> <invalidations> <hit_ratio>
FLUSH         FLUSH <count>
AUTH          OK | ERR invalid_credentials
any           ERR <message>
```
Error messages: `missing_key`, `missing_tag`, `missing_tags`, `missing_keys`, `empty_tags`, `empty_keys`, `invalid_ttl`, `invalid_amount`, `key_too_long`, `value_too_large`, `too_many_tags`, `tag_too_long`, `value is not an integer`, `integer overflow`, `unknown_command`, `unauthorized`, `invalid_credentials`, `line_too_long` (the connection is closed after this one).

## TCP Protocol Examples
Example session (using `nc` and showing literal tabs as ↹ for clarity):
```
PUT↹user:1↹60000↹users,trial↹hello world
OK
ADD↹counter:new↹-↹counters↹100
ADDED
ADD↹counter:new↹-↹-↹200
EXISTS
INCR↹page_views↹1↹86400000↹metrics
VALUE↹1
INCR↹page_views↹5
VALUE↹6
DECR↹user_quota↹10↹-↹quotas
VALUE↹-10
GET↹user:1
VALUE↹hello world
INV_TAG↹trial
INV_TAG↹1
GET↹user:1
NF
```

## Command Details
- **PUT**: Store/update a value (upsert)
- **ADD**: Atomically add only if key doesn't exist (returns ADDED/EXISTS)
- **INCR**: Atomically increment numeric value (by=1 if omitted, creates if not exists)
- **DECR**: Atomically decrement numeric value (by=1 if omitted, creates if not exists)
- **GET**: Retrieve value (returns `VALUE <data>`, or `NF` when the key is not found)
- **DEL**: Delete key (returns DEL ok/nf)
- **INV_TAG**: Invalidate all keys with tag (returns count)
- **INV_TAGS_ANY** / **INV_TAGS_ALL**: Invalidate keys carrying any / all of the listed tags
- **INV_KEYS**: Delete several keys at once
- **KEYS_BY_TAG**: List keys by tag
- **STATS**: Server statistics
- **FLUSH**: Remove every entry

Notes:
- `AUTH` is described above; it is only required when `security.tcp_require_auth` is on.
- Keys and tags must not contain tabs or newlines; tags and the keys in list commands must not contain commas. Values may contain tabs but not newlines (escape them client-side, as the PHP SDK does).
- `-` means no TTL or no tags. A TTL that is not a whole number of milliseconds is rejected with `ERR invalid_ttl`.
- Everything must be UTF-8 text; a line that is not closes the connection.
- **Pipelining:** you may send many commands without waiting. Responses come back in order, and the server writes a batch of responses with a single system call.
- A line may be at most roughly `max_value_length + max_key_length × (max_tags_per_entry + 1)` bytes (about 1.1 MB with defaults).

