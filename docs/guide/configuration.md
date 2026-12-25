# Configuration

TagCache uses a configuration file system similar to `php.ini` or `nginx.conf` for persistent settings. All configuration changes persist across server restarts.

## Configuration File Location

TagCache uses the first of:
1. The path in the `TAGCACHE_CONFIG` environment variable
2. `tagcache.conf` in the current working directory
3. `tagcache.conf` in the user config directory (`~/.config/tagcache/` on Linux, `~/Library/Application Support/tagcache/` on macOS)

If none exists, `tagcache.conf` is created in the current directory with defaults. The systemd unit and the Docker image set `TAGCACHE_CONFIG` (`/var/lib/tagcache/tagcache.conf` and `/data/tagcache.conf`); use the same variable when running `tagcache config ...` against them.

```bash
# Check current configuration file path
tagcache config path

# Show the effective configuration (file + environment overrides)
tagcache config show
```

## Configuration Management Commands

```bash
# Create configuration file with defaults (if it doesn't exist)
tagcache config show  # Creates tagcache.conf with defaults

# Change authentication credentials
tagcache config set authentication.username "my_admin"
tagcache config set authentication.password "secure_password_123"

# Change server settings
tagcache config set server.http_port 9090
tagcache config set server.tcp_port 1985
tagcache config set server.num_shards 32

# Change cache settings
tagcache config set cache.max_key_length 2048
tagcache config set logging.level "debug"

# Reset to defaults
tagcache config reset

# View example configuration
cat tagcache.conf.example
```

## Configuration Sections

Every setting is optional; anything missing from the file keeps its default. See `tagcache.conf.example` for the annotated list.

| Section | Setting | Effect |
|---------|---------|--------|
| `[server]` | `bind_address` | Interface all listeners bind to. `0.0.0.0` (default) = every interface, `127.0.0.1` = this machine only |
| | `http_port`, `tcp_port`, `redis_port` | Listening ports (`redis_port = 0` disables the Redis listener) |
| | `num_shards` | Number of cache shards |
| | `cleanup_interval_seconds` | How often expired entries and login tokens are swept |
| | `allowed_origin` | Restrict CORS to one origin |
| `[authentication]` | `username`, `password` | Credentials for the HTTP API and the Redis port |
| | `token_lifetime_seconds` | Lifetime of tokens from `/auth/login` (0 = never expire) |
| `[cache]` | `default_ttl_seconds` | TTL for writes that do not specify one (0 = none) |
| | `max_key_length`, `max_value_length`, `max_tags_per_entry` | Limits; larger requests are rejected (`max_key_length` also limits each tag) |
| | `max_memory_mb` | Memory limit for stored data in MB (0 = no limit, the default). See [Memory limit and eviction](../guide/eviction.md) |
| | `eviction_policy` | What to remove at the limit (default `allkeys-lru`) |
| `[logging]` | `level`, `format`, `file` | Log level (unless `RUST_LOG` is set), `pretty` or `json`, optional log file |
| `[cluster]` | `node`, `secret`, `[[cluster.nodes]]` | Several servers sharing the keys. See [Clustering](../guide/clustering.md) |
| `[performance]` | `tcp_nodelay`, `tcp_keepalive_seconds` | Socket options for client connections |
| | `max_connections` | Concurrent connections per protocol port (TCP and Redis) |
| `[security]` | `require_auth` | `false` turns authentication off for HTTP and Redis |
| | `tcp_require_auth` | `true` makes the TCP protocol port require `AUTH` (default `false`) |
| | `rate_limit_per_minute`, `allowed_ips` | **Reserved - not enforced.** Use a firewall or reverse proxy |

## Configuration Changes

```bash
# Change password via configuration (takes effect after a server restart)
tagcache config set authentication.password "new_password"

# Change password via the API (takes effect immediately and is written to the config file)
tagcache --username admin --password current_password change-password "new_password"
```

**Important:** apart from credential changes made through the API, a server restart is required for configuration changes to take effect.


## Development build and environment variables

## Build & Run (Development)
```bash
cargo build --release
./target/release/tagcache
```
The server starts HTTP on `:8888`, the TCP protocol on `:1984` and the Redis-compatible protocol on `:6379` by default.

## Environment Variables
Environment variables override the configuration file:

| Variable | Overrides | Default |
|----------|-----------|---------|
| `TAGCACHE_CONFIG` | path of the configuration file | see below |
| `BIND_ADDRESS` | `server.bind_address` (interface to listen on) | 0.0.0.0 |
| `TCP_REQUIRE_AUTH` | `security.tcp_require_auth` | false |
| `PORT` | `server.http_port` | 8888 |
| `TCP_PORT` | `server.tcp_port` | 1984 |
| `REDIS_PORT` | `server.redis_port` (0 disables) | 6379 |
| `NUM_SHARDS` | `server.num_shards` | 16 |
| `CLEANUP_INTERVAL_SECONDS` | `server.cleanup_interval_seconds` | 60 |
| `MAX_MEMORY_MB` | `cache.max_memory_mb` | 0 (no limit) |
| `CLUSTER_NODE`, `CLUSTER_SECRET`, `CLUSTER_NODES` | `[cluster]` | off |
| `EVICTION_POLICY` | `cache.eviction_policy` | `allkeys-lru` |
| `CLEANUP_INTERVAL_MS` | sweep interval in milliseconds (wins over the seconds setting) | - |
| `TAGCACHE_USERNAME` / `TAGCACHE_PASSWORD` | `authentication.username` / `.password` | admin / password |
| `ALLOWED_ORIGIN` | `server.allowed_origin` (CORS) | any origin |
| `RUST_LOG` | `logging.level` | info |

Legacy names still accepted: `TC_HTTP_PORT`, `TC_TCP_PORT`, `TC_NUM_SHARDS`, `TC_SWEEP_INTERVAL_MS`.

The CLI client reads `TAGCACHE_USERNAME`, `TAGCACHE_PASSWORD` and `TAGCACHE_TOKEN` too.
