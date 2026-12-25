# 🚀 TagCache

<div align="center">

  <img src="assets/cover.png" alt="Tagcache Banner with Logo" width="100%" />


**A lightning-fast, tag-aware in-memory cache server written in Rust**

*Built for speed, designed for simplicity, ready for production*

**🌐 Website: [tagcache.hrr.bd](https://tagcache.hrr.bd)**

[![Website](https://img.shields.io/badge/website-tagcache.hrr.bd-5ee07f?style=for-the-badge)](https://tagcache.hrr.bd)
[![Rust](https://img.shields.io/badge/rust-%23000000.svg?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![License](https://img.shields.io/badge/license-MIT-blue?style=for-the-badge)](LICENSE)
[![Cross Platform](https://img.shields.io/badge/platform-macOS%20%7C%20Linux%20%7C%20Windows-lightgrey?style=for-the-badge)](https://github.com/aminshamim/tagcache/releases)

</div>

---

## ⚡ What is TagCache?

TagCache is a high-performance, sharded, tag-aware in-memory cache server that offers:

🔹 **JSON HTTP API** (port 8888) - RESTful interface for web applications
🔹 **TCP Protocol** (port 1984) - Low-latency, tab-delimited line protocol with pipelining
🔹 **Redis-Compatible Protocol** (port 6379) - Point existing Redis clients at TagCache for string caching
🔹 **Tag-based Invalidation** - Organize and clear related data efficiently
🔹 **Atomic Operations** - ADD, INCR, DECR with race-condition protection
🔹 **Memory Limit & Eviction** - The eight Redis eviction policies (LRU, LFU, random, TTL), changeable while running
🔹 **Clustering** - Spread keys over several nodes; Redis Cluster clients work unchanged
🔹 **Client Libraries** - Rust, JavaScript/TypeScript, Python, Go, .NET / ASP.NET Core, Java, Kotlin, PHP, Swift, Mojo
🔹 **AI Agent Support (MCP)** - Claude Code, Codex, Cursor, VS Code / Copilot, Windsurf, Zed and other MCP clients can inspect and manage the cache
🔹 **Built-in Web Dashboard** - Beautiful React UI for monitoring and management
🔹 **CLI Interface** - Complete command-line control
🔹 **Production Ready** - Authentication, monitoring, and deployment tools

[![Financial Contributors on Open Collective](https://opencollective.com/tagcache/all/badge.svg?label=financial+contributors)](https://opencollective.com/tagcache)

## ✨ Key Features

| Feature | Description |
|---------|-------------|
| 🏎️ **Blazing Fast** | Multi-shard design with DashMap + hash sharding for maximum concurrency |
| 🏷️ **Tag-Aware** | Associate multiple tags with keys for advanced invalidation strategies |
| ⚛️ **Atomic Operations** | ADD, INCR, DECR with race-condition protection like Redis |
| ⏱️ **Flexible TTL** | Precise expiration control in milliseconds or seconds |
| 🔄 **Three Protocols** | JSON HTTP API, high-performance TCP protocol, or the Redis protocol (RESP2) |
| 🧹 **Eviction** | Optional memory limit with `allkeys-lru` (default), LFU, random, volatile and TTL policies - see [Memory limit and eviction](#memory-limit-and-eviction) |
| 🧩 **Clustering** | Sharding over several nodes with cluster-wide tag invalidation - see [Clustering](#-clustering) |
| 📦 **SDKs in 10 languages** | One API in every language - see [Client Libraries](#-client-libraries) |
| 🤖 **MCP server built in** | `tagcache mcp` connects AI coding agents - see [AI Agents (MCP)](#-ai-agents-mcp) |
| 📊 **Rich Monitoring** | Real-time statistics, performance metrics, and health checks |
| 🔐 **Authentication** | HTTP API and Redis port require credentials (the native TCP port does not - see [security](#-authentication--security)) |
| 🌍 **Cross-Platform** | Native support for macOS, Linux, and Windows |
| 📦 **Easy Deploy** | Homebrew, Debian packages, Docker, and binary releases |

## 📖 Documentation

The full documentation is in [`docs/`](docs/guide/introduction.md): a guide, the API reference, a page per client library, the AI agent setup and the [benchmarks](docs/benchmarks.md). It reads as plain Markdown on GitHub and also builds into a website:

```bash
cd docs
npm install
npm run dev      # live preview
npm run build    # static site in docs/.vitepress/dist
```

## 📚 Table of Contents

- [🚀 Quick Start](#-quick-start)
- [📥 Installation](#-installation)
- [⚙️ Configuration Management](#%EF%B8%8F-configuration-management)
- [🔐 Authentication & Security](#-authentication--security)
- [💻 Command Line Interface](#-command-line-interface-cli)
- [🌐 HTTP JSON API](#-http-json-api)
- [⚡ TCP Protocol](#-tcp-protocol)
- [🟥 Redis Compatibility](#-redis-compatibility)
- [📊 Performance Testing](#-performance-testing)
- [🤖 AI Agents (MCP)](#-ai-agents-mcp)
- [📦 Client Libraries](#-client-libraries)
- [🧩 Clustering](#-clustering)
- [🐳 Docker](#-docker)
- [🔧 Development](#-development)

## 🚀 Quick Start

```bash
# Install (choose your method)
brew install aminshamim/tap/tagcache

# Start server
tagcache server

# Use CLI with default credentials (admin/password)
export TAGCACHE_USERNAME=admin TAGCACHE_PASSWORD=password   # or pass --username / --password
tagcache put "hello" "world"
tagcache add "counter" "100"
tagcache increment "page_views" --by 1
tagcache decrement "quota" --by 5
tagcache get key "hello"
tagcache stats

# Or use any Redis client
redis-cli -a password set hello world

# Visit web dashboard
open http://localhost:8888
```

**Dashboard sign-in (defaults):** <http://localhost:8888> · username `admin` · password `password`. Change them before the server is reachable by anyone else: see [Authentication & Security](#-authentication--security).

## 📥 Installation

### 📦 Pre-built Binaries (Recommended)

Download the latest binaries from our [GitHub Releases](https://github.com/aminshamim/tagcache/releases/latest) page.

#### 🍎 macOS (Intel & Apple Silicon)
```bash
# For macOS Intel (x86_64)
curl -L -o tagcache-macos-x86_64.tar.gz \
  https://github.com/aminshamim/tagcache/releases/latest/download/tagcache-macos-x86_64.tar.gz
tar xzf tagcache-macos-x86_64.tar.gz
sudo cp tagcache bench_tcp /usr/local/bin/

# For macOS Apple Silicon (ARM64/M1/M2/M3)
curl -L -o tagcache-macos-arm64.tar.gz \
  https://github.com/aminshamim/tagcache/releases/latest/download/tagcache-macos-arm64.tar.gz
tar xzf tagcache-macos-arm64.tar.gz
sudo cp tagcache bench_tcp /usr/local/bin/

# Verify installation
tagcache --version
```

#### 🐧 Linux (x86_64 & ARM64)
```bash
# For Linux x86_64
curl -L -o tagcache-linux-x86_64.tar.gz \
  https://github.com/aminshamim/tagcache/releases/latest/download/tagcache-linux-x86_64.tar.gz
tar xzf tagcache-linux-x86_64.tar.gz
sudo cp tagcache bench_tcp /usr/local/bin/

# For Linux ARM64 (Raspberry Pi, ARM servers)
curl -L -o tagcache-linux-arm64.tar.gz \
  https://github.com/aminshamim/tagcache/releases/latest/download/tagcache-linux-arm64.tar.gz
tar xzf tagcache-linux-arm64.tar.gz
sudo cp tagcache bench_tcp /usr/local/bin/

# Verify installation
tagcache --version
```

The pre-built Linux binaries, the `.deb` and the `.rpm` need glibc 2.34 or newer: Ubuntu 22.04+,
Debian 12+, RHEL / AlmaLinux / Rocky 9+, Fedora. On older systems (and on Alpine) use the static
`-musl` archives, which have no such requirement.

#### 🪟 Windows
```bash
# Download and extract
curl -L -o tagcache-windows-x86_64.zip \
  https://github.com/aminshamim/tagcache/releases/latest/download/tagcache-windows-x86_64.zip
# Extract tagcache.exe and bench_tcp.exe to your preferred location
# Add to PATH or run directly: .\tagcache.exe --version
```

### 🍺 Homebrew (macOS/Linux)
```bash
# Add our tap and install
brew tap aminshamim/tap
brew install tagcache

# Or install directly
brew install aminshamim/tap/tagcache

# Verify installation
tagcache --version
```

### 🐧 Debian/Ubuntu (APT)
```bash
curl -fsSL https://aminshamim.github.io/tagcache/install.sh | sudo sh
```
One command: it adds the signed TagCache repository and installs the package. From then on
`sudo apt install tagcache` and `sudo apt upgrade` work as for any other package.
[Read the script](https://github.com/aminshamim/tagcache/blob/main/docs/public/install.sh) before running it if you like.

The same thing by hand:
```bash
# Add the TagCache repository (once)
curl -fsSL https://aminshamim.github.io/tagcache/apt/tagcache.gpg \
  | sudo tee /usr/share/keyrings/tagcache.gpg >/dev/null
echo "deb [signed-by=/usr/share/keyrings/tagcache.gpg] https://aminshamim.github.io/tagcache/apt stable main" \
  | sudo tee /etc/apt/sources.list.d/tagcache.list

# Install; from now on `sudo apt upgrade` also brings new versions
sudo apt update
sudo apt install tagcache

# Start and enable the service
sudo systemctl enable tagcache
sudo systemctl start tagcache

# Check status
sudo systemctl status tagcache
```
The repository has packages for x86_64 and ARM64 and is signed; the key's fingerprint is
`D3A2 C2CF 0A32 4CF4 B35B  4CA0 3CCB A27A 34A0 3E0F`.

Prefer a single file? Download the `.deb` and install it directly:
```bash
# Download the latest .deb package (x86_64)
curl -L -o tagcache.deb \
  https://github.com/aminshamim/tagcache/releases/latest/download/tagcache-linux-amd64.deb

# ...or for ARM64 (Raspberry Pi OS 64-bit, ARM servers)
curl -L -o tagcache.deb \
  https://github.com/aminshamim/tagcache/releases/latest/download/tagcache-linux-arm64.deb

# Install the package
sudo dpkg -i tagcache.deb

# Or if you prefer to auto-resolve dependencies
sudo apt install ./tagcache.deb

# Start and enable the service
sudo systemctl enable tagcache
sudo systemctl start tagcache

# Check status
sudo systemctl status tagcache
```

### 🔴 RHEL/CentOS/Fedora (RPM)
```bash
# Download the latest .rpm package (x86_64)
curl -L -o tagcache.rpm \
  https://github.com/aminshamim/tagcache/releases/latest/download/tagcache-linux-x86_64.rpm

# ...or for ARM64
curl -L -o tagcache.rpm \
  https://github.com/aminshamim/tagcache/releases/latest/download/tagcache-linux-aarch64.rpm

# Install the package
sudo rpm -ivh tagcache.rpm

# Or using dnf/yum
sudo dnf install ./tagcache.rpm

# Start and enable the service
sudo systemctl enable tagcache
sudo systemctl start tagcache

# Check status
sudo systemctl status tagcache
```

### 🏔️ Alpine Linux
```sh
# Static (musl) build. On ARM64 use tagcache-linux-arm64-musl.tar.gz instead
wget -O tagcache.tar.gz \
  https://github.com/aminshamim/tagcache/releases/latest/download/tagcache-linux-x86_64-musl.tar.gz
tar xzf tagcache.tar.gz
install -m 755 tagcache bench_tcp /usr/local/bin/

# Verify installation
tagcache --version

# Optional: run it as an OpenRC service (as root)
addgroup -S tagcache
adduser -S -D -H -h /var/lib/tagcache -s /sbin/nologin -G tagcache tagcache
install -m 755 tagcache.initd /etc/init.d/tagcache
rc-update add tagcache default
rc-service tagcache start
rc-service tagcache status
```
The service keeps its settings in `/var/lib/tagcache/tagcache.conf` and logs to `/var/log/tagcache/tagcache.log`.

### 🐳 Docker
```bash
# Run with default ports
docker run -d --name tagcache \
  -p 8888:8888 -p 127.0.0.1:1984:1984 \
  ghcr.io/aminshamim/tagcache:latest

# Or with custom configuration
docker run -d --name tagcache \
  -p 9090:8888 -p 1985:1984 \
  -e NUM_SHARDS=32 \
  -e CLEANUP_INTERVAL_MS=5000 \
  -e TAGCACHE_PASSWORD=change-me \
  ghcr.io/aminshamim/tagcache:latest

# Check logs
docker logs tagcache
```

### 🦀 From Source (Rust)
```bash
# Install from Git (latest development version)
cargo install --git https://github.com/aminshamim/tagcache --features embed-ui

# Or clone and build locally
git clone https://github.com/aminshamim/tagcache.git
cd tagcache
(cd app && npm ci && npm run build)   # optional: build the web dashboard to embed it
cargo build --release
```
Without the dashboard build step the server still compiles and serves a plain status page at `/`.

### 📋 Available Downloads

Each release includes binaries for all major platforms:

| Platform | Architecture | Download |
|----------|-------------|----------|
| **macOS** | Intel (x86_64) | `tagcache-macos-x86_64.tar.gz` |
| **macOS** | Apple Silicon (ARM64) | `tagcache-macos-arm64.tar.gz` |
| **Linux** | x86_64 | `tagcache-linux-x86_64.tar.gz` |
| **Linux** | ARM64 | `tagcache-linux-arm64.tar.gz` |
| **Linux** | x86_64 (musl) | `tagcache-linux-x86_64-musl.tar.gz` |
| **Linux** | ARM64 (musl) | `tagcache-linux-arm64-musl.tar.gz` |
| **Windows** | x86_64 | `tagcache-windows-x86_64.zip` |
| **Debian / Ubuntu** | x86_64 | `tagcache-linux-amd64.deb` |
| **Debian / Ubuntu** | ARM64 | `tagcache-linux-arm64.deb` |
| **Fedora / RHEL** | x86_64 | `tagcache-linux-x86_64.rpm` |
| **Fedora / RHEL** | ARM64 | `tagcache-linux-aarch64.rpm` |

The musl archives are fully static: they run on Alpine and on any other Linux, whatever its C library.
The `.deb` and `.rpm` files are also published under versioned names (`tagcache_X.Y.Z_amd64.deb`, `tagcache-X.Y.Z-1.x86_64.rpm`).

### ✅ Verify Installation

After installation, verify TagCache is working:

```bash
# Check version
tagcache --version

# Verify bench_tcp is also available (prints usage)
bench_tcp --help

# Start server (Ctrl+C to stop)
tagcache server

# In another terminal, test basic operations
tagcache --username admin --password password put "test" "hello world"
tagcache --username admin --password password get key "test"
tagcache --username admin --password password stats

# Test performance with bench_tcp
bench_tcp --host localhost --port 1984 --conns 32 --duration 5

# Open web dashboard
open http://localhost:8888  # macOS
# or visit http://localhost:8888 in your browser
```

### 📋 What's Included in Each Distribution

All TagCache distributions include both binaries:

- **`tagcache`** - Main cache server with CLI interface
- **`bench_tcp`** - High-performance TCP protocol benchmark tool

Both tools are available in:
- ✅ All binary releases (.tar.gz, .zip)
- ✅ Debian packages (.deb) - installed to `/usr/bin/`
- ✅ RPM packages (.rpm) - installed to `/usr/bin/`
- ✅ Homebrew formula
- ✅ Docker images

## ⚙️ Configuration

### 🔧 Build & Run (Development)
```bash
cargo build --release
./target/release/tagcache
```
The server starts HTTP on `:8888`, the TCP protocol on `:1984` and the Redis-compatible protocol on `:6379` by default.

### 🌍 Environment Variables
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

## ⚙️ Configuration Management

TagCache uses a configuration file system similar to `php.ini` or `nginx.conf` for persistent settings. All configuration changes persist across server restarts.

### 📁 Configuration File Location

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

### 🔧 Configuration Management Commands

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

### 📝 Configuration Sections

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
| | `max_memory_mb` | Memory limit for stored data in MB (0 = no limit, the default). See [Memory limit and eviction](#memory-limit-and-eviction) |
| | `eviction_policy` | What to remove at the limit (default `allkeys-lru`) |
| `[logging]` | `level`, `format`, `file` | Log level (unless `RUST_LOG` is set), `pretty` or `json`, optional log file |
| `[cluster]` | `node`, `secret`, `[[cluster.nodes]]` | Several servers sharing the keys. See [Clustering](#-clustering) |
| `[performance]` | `tcp_nodelay`, `tcp_keepalive_seconds` | Socket options for client connections |
| | `max_connections` | Concurrent connections per protocol port (TCP and Redis) |
| `[security]` | `require_auth` | `false` turns authentication off for HTTP and Redis |
| | `tcp_require_auth` | `true` makes the TCP protocol port require `AUTH` (default `false`) |
| | `rate_limit_per_minute`, `allowed_ips` | **Reserved - not enforced.** Use a firewall or reverse proxy |

### 🔄 Configuration Changes

```bash
# Change password via configuration (takes effect after a server restart)
tagcache config set authentication.password "new_password"

# Change password via the API (takes effect immediately and is written to the config file)
tagcache --username admin --password current_password change-password "new_password"
```

**Important:** apart from credential changes made through the API, a server restart is required for configuration changes to take effect.


### Memory limit and eviction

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

## 🔐 Authentication & Security

TagCache includes built-in authentication with default credentials and flexible management options.

### 🚀 Quick Start - Default Credentials
TagCache starts with well-known default credentials:
- **Username:** `admin`
- **Password:** `password`

**⚠️ Security Notice:** Change the default password immediately in production!

### 🛠️ Password Management CLI Commands

#### Change Password
```bash
# Change the password (requires current credentials)
tagcache --username admin --password password change-password "your-new-secure-password"
```

#### Reset to Defaults
```bash
# Master reset to default credentials (requires current credentials)
tagcache --username admin --password current-password reset-credentials
# After reset: username=admin, password=password
```

#### Example Password Management Flow
```bash
# 1. Change from defaults
tagcache --username admin --password password change-password "MySecure123!"

# 2. Use new password for operations
tagcache --username admin --password "MySecure123!" stats

# 3. Reset if needed (emergency recovery)
tagcache --username admin --password "MySecure123!" reset-credentials
```

### ⚠️ What Is (and Is Not) Authenticated

| Interface | Authentication |
|-----------|----------------|
| HTTP API (port 8888) | Basic Auth or Bearer token. Only `/health` and the dashboard's static files are public |
| Redis-compatible port (6379) | `AUTH <password>` or `AUTH <username> <password>` |
| TagCache TCP protocol (port 1984) | **Off by default**: anyone who can reach the port can read, write and flush the cache. Set `security.tcp_require_auth = true` to require `AUTH` on every connection |

By default all three listeners bind to every network interface (`0.0.0.0`). If clients run on the same machine, set `server.bind_address = "127.0.0.1"` (or `BIND_ADDRESS=127.0.0.1`). Otherwise keep the TCP port on a private network or behind a firewall, and never expose it to the internet.

None of the listeners use TLS, so credentials and data travel unencrypted; put a TLS-terminating proxy in front for anything crossing an untrusted network. There is no login rate limiting either, so choose a long random password. The configuration file stores the password in plain text and is created readable by its owner only.

### 🌐 Authentication for HTTP API

All API endpoints (except `/health`) require authentication using Basic Auth:

```bash
# Using current credentials
curl -u admin:password http://localhost:8888/stats

# Or with explicit Basic Auth header
echo -n "admin:password" | base64  # YWRtaW46cGFzc3dvcmQ=
curl -H "Authorization: Basic YWRtaW46cGFzc3dvcmQ=" http://localhost:8888/stats
```

### 🔄 Advanced Authentication (Tokens & Rotation)

#### Login for Token-Based Auth
```bash
# Get an auth token (alternative to Basic Auth)
curl -s -X POST http://localhost:8888/auth/login \
  -H 'Content-Type: application/json' \
  -d '{"username":"admin","password":"password"}'
```
Response:
```json
{"token":"<48-char-random>","expires_in":3600}
```
`expires_in` is `authentication.token_lifetime_seconds`; after that the token is rejected and you log in again. Changing, rotating or resetting credentials invalidates every token.

#### Using Tokens
```bash
# Use token instead of username/password
TOKEN="your-token-here"
curl -H "Authorization: Bearer $TOKEN" http://localhost:8888/stats
```

#### Credential Rotation (Advanced)
```bash
# Rotate to new random credentials (invalidates all tokens, saved to the config file)
curl -X POST http://localhost:8888/auth/rotate \
  -H "Authorization: Bearer $TOKEN"
```
Response:
```json
{"ok":true,"username":"newRandomUser","password":"newRandomPass"}
```

### 🔒 Security Best Practices

1. **Change Default Password:** Always change from `admin/password` in production
2. **Use HTTPS:** Put TagCache behind a TLS proxy (nginx, Caddy, Traefik)
3. **Network Security:** Bind to `127.0.0.1` when possible (`server.bind_address`). Firewall the ports, above all the unauthenticated TCP port 1984 (TagCache listens on all interfaces)
4. **Environment Variables:** Set `ALLOWED_ORIGIN` for CORS restrictions
5. **Regular Rotation:** Use the CLI or API to rotate credentials periodically

### 🎯 Authentication Summary
- **Default:** `admin` / `password` (change immediately!)
- **CLI Management:** `change-password` and `reset-credentials` commands
- **API Access:** Basic Auth for all endpoints (except `/health`)
- **Redis port:** `AUTH` with the same credentials
- **TCP port 1984:** `AUTH` when `security.tcp_require_auth = true` (off by default)
- **Web Dashboard:** Integrated login with token management
- **Token-based:** Optional Bearer token authentication
- **Emergency Recovery:** Master reset command available

---

## 💻 Command Line Interface (CLI)

TagCache includes a comprehensive CLI for all cache operations. Perfect for scripts, testing, and interactive use.

### Quick Start
```bash
# Start server
tagcache server

# Basic operations
tagcache --username <user> --password <pass> put mykey "my value" --tags "tag1,tag2"
tagcache --username <user> --password <pass> get key mykey
tagcache --username <user> --password <pass> stats
```
Client commands talk to the HTTP API on `localhost:8888`; use `--host` / `--port` for another server. Credentials can also come from `TAGCACHE_USERNAME` / `TAGCACHE_PASSWORD` (or `TAGCACHE_TOKEN`).

### Available Commands

#### 📦 Cache Operations
- `tagcache put <key> <value>` - Store data with optional tags and TTL
- `tagcache add <key> <value>` - Atomically add data (fails if key exists)
- `tagcache increment <key>` - Atomically increment numeric value (creates if not exists)
- `tagcache decrement <key>` - Atomically decrement numeric value (creates if not exists)
- `tagcache get key <key>` - Retrieve value by key
- `tagcache get tag <tags>` - List keys for each of the comma-separated tags
- `tagcache flush key <key>` - Remove specific key
- `tagcache flush tag <tags>` - Remove all keys carrying any of the tags
- `tagcache flush all` - Clear entire cache

#### 📊 Monitoring & Status
- `tagcache stats` - Show detailed statistics
- `tagcache status` - Show server status
- `tagcache health` - Health check (no auth required)
- `tagcache restart` - Restart instructions

#### 🔐 Security & Authentication
- `tagcache change-password <new-password>` - Change the password
- `tagcache reset-credentials` - Reset to default admin/password

#### 🚀 Server Management
- `tagcache server` - Start the TagCache server
- `tagcache config show|set|reset|path` - Manage the configuration file

### CLI Examples
```bash
# Store session data with 1-hour TTL
tagcache put "session:abc123" "user_data" --tags "session,user:1001" --ttl-ms 3600000

# Atomically add new user counter (fails if exists)
tagcache add "user:new" "100" --tags "counter,user"

# Increment a counter (creates with value 1 if doesn't exist)
tagcache increment "page_views" --by 1 --tags "metrics,counter"

# Increment by custom amount
tagcache increment "user:points:123" --by 50 --tags "points,user:123"

# Decrement with TTL (useful for rate limiting)
tagcache decrement "rate_limit:api:user123" --by 1 --ttl-ms 60000 --tags "rate_limit"

# List the keys tagged "session", then the keys tagged "active"
tagcache get tag "session,active"

# Remove every key tagged "session" or "expired"
tagcache flush tag "session,expired"

# Check cache performance
tagcache stats
```

📖 **[Complete CLI Documentation](docs/reference/cli.md)**

---

## 🌐 HTTP JSON API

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

### Endpoint Overview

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

### POST /put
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

### POST /add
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

### POST /incr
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

### POST /decr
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

### GET /get/:key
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

### GET /keys-by-tag?tag=TAG&limit=N
```bash
curl $AUTH 'http://127.0.0.1:8888/keys-by-tag?tag=users&limit=50'
```
Response:
```json
{"keys":["user:42", "user:7"]}
```

### POST /invalidate-key
```bash
curl $AUTH -X POST http://127.0.0.1:8888/invalidate-key \
  -H 'Content-Type: application/json' \
  -d '{"key":"user:42"}'
```
Response: `{"success":true,"count":null}` (`success` is `false` if the key did not exist)

### POST /invalidate-tag
```bash
curl $AUTH -X POST http://127.0.0.1:8888/invalidate-tag \
  -H 'Content-Type: application/json' \
  -d '{"tag":"trial"}'
```
Response: `{"success":true,"count":<removed>}`

### POST /invalidate/tags
Remove keys by several tags. `mode` is `"any"` (default: keys with at least one of the tags) or `"all"` (keys with every tag).
```bash
curl $AUTH -X POST http://127.0.0.1:8888/invalidate/tags \
  -H 'Content-Type: application/json' \
  -d '{"tags":["users","trial"],"mode":"all"}'
```
Response: `{"success":true,"count":<removed>}`

### POST /invalidate/keys and POST /keys/bulk/delete
```bash
curl $AUTH -X POST http://127.0.0.1:8888/invalidate/keys \
  -H 'Content-Type: application/json' \
  -d '{"keys":["user:42","user:7"]}'
```
Response: `{"success":true,"count":<removed>}`

### POST /flush
Remove every entry.
```bash
curl $AUTH -X POST http://127.0.0.1:8888/flush
```
Response: `{"success":true,"count":<removed>}`

### GET / PUT / DELETE /keys/:key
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

### GET /keys
All keys with metadata, newest first.
```json
{"keys":[{"key":"user:42","size":14,"ttl":59873,"tags":["users"],"created_ms":1766650000000}]}
```

### POST /keys/bulk/get
```bash
curl $AUTH -X POST http://127.0.0.1:8888/keys/bulk/get \
  -H 'Content-Type: application/json' \
  -d '{"keys":["user:42","missing"]}'
```
Response (missing keys are left out):
```json
{"items":[{"key":"user:42","value":{"name":"Ada"},"ttl_ms":59873,"tags":["users"],"created_ms":1766650000000}]}
```

### POST /search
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

### GET /stats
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

### Auth endpoints
| Endpoint | Body | Response |
|----------|------|----------|
| `POST /auth/login` (no auth header needed) | `{"username":"..","password":".."}` | `{"token":"..","expires_in":3600}` or `401` |
| `POST /auth/change_password` | `{"new_password":".."}` | `{"success":true}` |
| `POST /auth/rotate` | - | `{"ok":true,"username":"..","password":".."}` (new random credentials) |
| `POST /auth/reset` | - | `{"success":true}` (back to `admin` / `password`) |

All three changes apply immediately, are written to the configuration file and invalidate existing tokens.

### GET /health and GET /system
```bash
curl http://127.0.0.1:8888/health
# -> {"status":"ok","time":"2025-01-01T00:00:00+00:00"}
curl $AUTH http://127.0.0.1:8888/system
# -> {"cpu_cores":[...],"core_count":8,"global_cpu_usage":3.1,"total_memory":...,"used_memory":...,"timestamp":"..."}
```

---

## ⚡ TCP Protocol
Line-based, tab-delimited text protocol on port 1984. One command per line. Fields separated by `\t` (TAB). Newline terminates command. Command names are case-insensitive.

> ⚠️ Authentication on this port is **off by default**. Turn it on with `security.tcp_require_auth = true` (or `TCP_REQUIRE_AUTH=true`), or only expose the port to trusted networks.

### TCP authentication (optional)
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

### TCP Protocol Examples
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

### Command Details
- **PUT**: Store/update a value (upsert)
- **ADD**: Atomically add only if key doesn't exist (returns ADDED/EXISTS)
- **INCR**: Atomically increment numeric value (by=1 if omitted, creates if not exists)
- **DECR**: Atomically decrement numeric value (by=1 if omitted, creates if not exists)
- **GET**: Retrieve value (returns VALUE <data> or NF for not found)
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

---

## 🟥 Redis Compatibility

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

### Supported commands

| Group | Commands |
|-------|----------|
| Connection | `AUTH`, `HELLO` (protocol 2), `PING`, `ECHO`, `SELECT 0`, `QUIT`, `CLIENT ...` (accepted), `COMMAND` (empty reply) |
| Strings | `GET`, `SET` (options `EX`, `PX`, `NX`, `XX`), `SETNX`, `SETEX`, `PSETEX`, `MGET`, `MSET`, `GETDEL`, `STRLEN` |
| Counters | `INCR`, `DECR`, `INCRBY`, `DECRBY` (the remaining TTL is kept, as in Redis) |
| Keys | `DEL`, `UNLINK`, `EXISTS`, `EXPIRE`, `PEXPIRE`, `TTL`, `PTTL`, `PERSIST`, `TYPE`, `KEYS`, `SCAN` |
| Server | `DBSIZE`, `INFO`, `FLUSHDB`, `FLUSHALL` |
| TagCache tags | `TC.TAG key tag [tag ...]` (set a key's tags), `TC.INVTAG tag [tag ...]` (remove keys with any of the tags), `TC.KEYS tag` |

### Differences from Redis - read before switching

- **Strings only.** Lists, hashes, sets, sorted sets, streams, pub/sub, transactions (`MULTI`), Lua scripts and blocking commands are not implemented; they answer `ERR unknown command`. Libraries that rely on them (for example queue systems, or cache *tagging* features built on Redis sets) will not work.
- **UTF-8 text only.** Binary values (compressed data, igbinary/msgpack/pickle output) are rejected. JSON and other text-only serialized data are fine.
- **Size limits apply**: keys up to `max_key_length` (1024 bytes), values up to `max_value_length` (1 MB) by default.
- **No persistence or replication**: a restart empties the cache.
- **One database**: only `SELECT 0`.
- **RESP2 only**: `HELLO 3` answers `NOPROTO`, which clients treat as "use RESP2".
- `SET` does not support `KEEPTTL`, `GET`, `EXAT` or `PXAT`. `KEYS`/`SCAN` patterns support `*`, `?` and `\` escapes but not `[...]` classes, and `SCAN` returns everything in one page.
- `INFO` reports `redis_version:7.0.0` so client libraries that check the version keep working.
- All ports share one keyspace: a key written with Redis `SET` is readable with HTTP `/get` and TCP `GET`, and can be tagged with `TC.TAG`.

---

## 🤖 AI Agents (MCP)

The `tagcache` binary doubles as a [Model Context Protocol](https://modelcontextprotocol.io) server, so coding agents can inspect and manage a running cache: find keys by tag or prefix, read values, check hit rate and memory, store values, invalidate by tag.

```bash
# Claude Code
claude mcp add tagcache --env TAGCACHE_USERNAME=admin --env TAGCACHE_PASSWORD=password -- tagcache mcp
```

Everywhere else it is the same three facts: command `tagcache`, arguments `["mcp"]`, and the `TAGCACHE_USERNAME` / `TAGCACHE_PASSWORD` environment variables. Add `--read-only` to let the agent look but not touch. Copy-paste setup for Claude Code, Claude Desktop, Codex, Cursor, VS Code and GitHub Copilot, Windsurf, Zed, Gemini CLI and any other MCP client is in **[docs/guide/mcp.md](docs/guide/mcp.md)**.

## 📦 Client Libraries

Clients with the same methods in every language, in [`sdk/`](sdk): Rust, JavaScript/TypeScript, Python, Go, .NET (with ASP.NET Core integration), Java, Kotlin, PHP, Swift and Mojo. The shared behaviour is described in [`sdk/README.md`](sdk/README.md). Redis clients need none of these: see [Redis Compatibility](#-redis-compatibility).

---

## 🧩 Clustering

One server holds as much as its memory allows. A cluster spreads the keys over several servers, so capacity and throughput grow with every node you add.

- **Any node answers for the whole cluster.** Send a request to whichever node you like; if the key lives on another node, the request is passed on. Tag invalidation, key listings, search, stats and flush run on every node and the answers are combined. The dashboard on any node shows the whole cluster.
- **Redis Cluster clients work unchanged.** TagCache answers `CLUSTER SLOTS`, `CLUSTER SHARDS` and `CLUSTER NODES` and uses the same key-to-slot rule as Redis (CRC16, 16384 slots, `{hash tags}`), so a cluster-aware client sends each key straight to the node that owns it. Plain (non-cluster) Redis clients work too; their commands are forwarded when needed.
- **There are no copies.** Each key lives on exactly one node. While a node is down its share of the keys is unavailable (`503 node_unreachable` over HTTP, `CLUSTERDOWN` on the Redis port); when it comes back it starts empty and refills, like after any cache miss. Tag invalidation keeps working on the nodes that are up and lists the ones it could not reach in `"unreachable"`.

### Setting it up

Give every node the same node list (same order), the same `secret`, and the same username and password. Only `node`, the node's own name, differs:

```toml
[cluster]
node = "a"                               # this server
secret = "change-me-at-least-16-chars"   # authenticates node-to-node requests

[[cluster.nodes]]
name = "a"
host = "10.0.0.1"   # the address clients and other nodes use; ports default to 8888 / 1984 / 6379

[[cluster.nodes]]
name = "b"
host = "10.0.0.2"

[[cluster.nodes]]
name = "c"
host = "10.0.0.3"
```

Or with environment variables (handy in containers):

```bash
CLUSTER_NODE=a \
CLUSTER_SECRET=change-me-at-least-16-chars \
CLUSTER_NODES="a=10.0.0.1,b=10.0.0.2,c=10.0.0.3" \
tagcache server
# a node on other ports: name=host:http_port:tcp_port:redis_port
```

To try it on one machine: `docker compose -f docker/cluster/docker-compose.yml up --build` starts three nodes.

```bash
curl -u admin:password http://10.0.0.2:8888/cluster     # nodes, their key ranges, and whether each answers
redis-cli -c -h 10.0.0.1 -a password set user:42 hello   # -c = cluster mode
```

### What to know before relying on it

| Topic | Behaviour |
|---|---|
| Changing the node list | Membership is fixed at start. To add or remove a node, change the list on every node and restart them. Keys whose owner changed are misses afterwards; nothing is migrated. |
| Node-to-node traffic | Plain HTTP on the HTTP port, authenticated by `secret`. Keep the nodes on a private network. |
| Credentials | Must be the same on every node. Changing or rotating them through the HTTP API or the dashboard applies to all reachable nodes. Login tokens belong to the node that issued them, so keep using that node (or use username/password). |
| Memory limit | `max_memory_mb` is per node. Changing it in the dashboard changes it on every node. |
| Multi-key Redis commands | `MGET`, `MSET`, `DEL` with several keys need all keys on one node, otherwise `CROSSSLOT`, as in Redis Cluster. Cluster clients split these for you; `{hash tags}` keep related keys together. |
| `KEYS`, `SCAN`, `DBSIZE` on the Redis port | Answer for the node you are connected to, as in Redis Cluster. `TC.KEYS`, `TC.INVTAG` and `FLUSHALL` cover the whole cluster. |
| Speed of forwarded requests | A request that arrives at the wrong node costs an extra hop. For full speed use a Redis Cluster client, which never needs forwarding. The `STATS` command of the TCP protocol reports the connected node only. |
| `tags` in `/stats` | Summed over nodes, so a tag used on three nodes counts three times. |

---

## 🐳 Docker
Build image (builds the dashboard and the server):
```bash
docker build -t tagcache:latest .
```
Run:
```bash
docker run --rm -p 8888:8888 -p 127.0.0.1:1984:1984 -p 6379:6379 tagcache:latest
```
Environment overrides:
```bash
docker run -e NUM_SHARDS=64 -e CLEANUP_INTERVAL_MS=5000 -e TAGCACHE_PASSWORD=change-me \
  -p 8888:8888 -p 127.0.0.1:1984:1984 -p 6379:6379 tagcache:latest
```
The image keeps its configuration in `/data/tagcache.conf`; mount a volume at `/data` to keep settings across containers. The examples publish port 1984 on `127.0.0.1` only because that protocol is not authenticated; other containers can still reach it over a shared Docker network.

## PHP Example
Provided under `examples/php/test.php`:
```bash
php examples/php/test.php
```
Set `TAGCACHE_URL` for a custom base URL, and `TAGCACHE_USER` / `TAGCACHE_PASS` for credentials (default `admin` / `password`).

---

## 📊 Performance Testing

### 🏁 Compared with other caches

Thousand operations per second, average of three 10-second rounds, measured with `memtier_benchmark` (200 connections, 100-byte values, 100k keys). Higher is better.

| Server | SET | GET | SET, pipeline 16 | GET, pipeline 16 | Mixed 1:10 |
|---|---|---|---|---|---|
| **TagCache 1.1.0** | **814** | **835** | **5,922** | **6,791** | **834** |
| Dragonfly 2.2 | 747 | 798 | 4,330 | 4,566 | 748 |
| Valkey 9 | 727 | 771 | 3,592 | 4,686 | 736 |
| Redis 8 | 705 | 728 | 4,893 | 6,098 | 747 |
| KeyDB 6.3 | 688 | 704 | 1,536 | 2,054 | 655 |
| Memcached 1.6 | 682 | 637 | 1,102 | 5,518 | 636 |
| Garnet | 557 | 591 | 4,548 | 5,250 | 609 |

How to read this: every server ran as a Docker container in the same Linux VM on one Apple M4 Max laptop, one at a time, pinned to 6 cores with the load generator on 4 others, persistence off, 6 threads for the multi-threaded servers, default settings otherwise. TagCache ran with authentication on; the others without. The unpipelined columns are close together because the load generator, not the server, is the limit there. A laptop VM is not a production server: treat the table as a relative comparison on one machine and measure on your own hardware before relying on it.

### 🚀 Built-in TCP Benchmark Tool

TagCache includes `bench_tcp`, a high-performance benchmarking tool that's **available in all distributions**:

```bash
# Basic benchmark (default: 127.0.0.1:1984, 32 connections, 10 seconds, GET)
bench_tcp

# Custom benchmark parameters
bench_tcp --host localhost --port 1984 --conns 64 --duration 15

# Benchmark different modes
bench_tcp --mode put    # Test PUT operations
bench_tcp --mode get    # Test GET operations (default)

# Custom TTL and key count
bench_tcp --ttl 30000 --keys 1000 --duration 5
```

#### Example Output:
```
Benchmark config: host=127.0.0.1 port=1984 conns=32 duration=10s keys=100 mode=get ttl_ms=60000
Results:
Total ops: 1877859
Throughput: 187785.90 ops/sec
Latency (microseconds): min 19.4 p50 166.2 p90 224.4 p95 244.6 p99 289.9 max 914.4 avg 170.2
```

#### Benchmark Options:
- `--host`, `--port` - Server address (default: 127.0.0.1, 1984)
- `--conns` - Concurrent connections (default: 32)
- `--duration` - Seconds to run (default: 10)
- `--mode` - Operation type: `get` (default) or `put`
- `--ttl` - TTL in milliseconds (default: 60000)
- `--keys` - Number of unique keys to cycle through (default: 100)

`bench_tcp` sends one command per round trip on each connection, so it measures request/response latency. Clients that pipeline (send several commands before reading) get far higher throughput. The Redis port can be measured with the standard tool: `redis-benchmark -p 6379 -a password -t set,get -P 16`.

**Installation Verification**: After installing TagCache from any source, `bench_tcp` should be immediately available:
```bash
# Verify installation
which bench_tcp
bench_tcp --help
```

### 🌐 HTTP Benchmarking via wrk
`put.lua`:
```lua
wrk.method = "POST"
wrk.path   = "/put"
wrk.headers["Content-Type"] = "application/json"
wrk.headers["Authorization"] = "Basic YWRtaW46cGFzc3dvcmQ="  -- admin:password
function request()
  local k = math.random(1,100000)
  return wrk.format(nil, nil, nil, '{"key":"k'..k..'","value":"v","tags":["t"],"ttl_ms":60000}')
end
```
Run:
```bash
wrk -t8 -c64 -d10s -s put.lua http://127.0.0.1:8888
```
`get.lua`:
```lua
math.randomseed(os.time())
wrk.headers["Authorization"] = "Basic YWRtaW46cGFzc3dvcmQ="  -- admin:password
function request()
  local k = math.random(1,100000)
  return wrk.format("GET", "/get/k"..k)
end
```
Run:
```bash
wrk -t8 -c64 -d10s -s get.lua http://127.0.0.1:8888
```

## Performance Tuning
- Increase `NUM_SHARDS` to reduce contention (power of 2 often helps hash distribution)
- Use `RUSTFLAGS="-C target-cpu=native"` for maximum local CPU optimizations
- Pin process / adjust OS networking (e.g. `ulimit -n`, TCP backlog) for very high concurrency
- Reduce JSON overhead by preferring the TCP or Redis protocol in latency-sensitive paths
- Pipeline commands on the TCP and Redis ports: the server answers a batch with a single write
- `/keys`, `/search` without tags, Redis `KEYS`/`SCAN` and each sweep scan the whole cache; avoid calling them in hot paths on large caches

## Limitations / Roadmap
- No persistence (in-memory only)
- The memory limit counts keys, values, tags and a per-key estimate, not the whole process: leave headroom (see [Memory limit and eviction](#memory-limit-and-eviction))
- Clustering is sharding only: no replicas, no failover, and the node list is fixed at start (see [Clustering](#-clustering))
- In a cluster, requests that reach the wrong node are forwarded at a fraction of direct speed; use a Redis Cluster client for full throughput
- Keys and values are UTF-8 text; there is no binary protocol or compression
- Authentication on the native TCP protocol is off by default (`security.tcp_require_auth`), and no listener offers TLS (use a private network or a TLS proxy)
- Redis compatibility covers string commands only (see [Redis Compatibility](#-redis-compatibility))
- `security.rate_limit_per_minute` and `security.allowed_ips` are not enforced yet
- Tag cardinality not bounded (monitor memory usage with many distinct tags)

---

## 🔧 Development
Run in debug:
```bash
cargo run
```
Run the tests:
```bash
cargo test
```
Run benchmarks (release recommended):
```bash
cargo build --release
./target/release/bench_tcp --mode get --conns 32 --duration 5 --keys 5000
```

## License
MIT License - see [LICENSE](LICENSE) file for details.

---

## 👨‍💻 Author

**Md. Aminul Islam Sarker**
- 📧 Email: [aminshamim@gmail.com](mailto:aminshamim@gmail.com)
- 💼 LinkedIn: [https://www.linkedin.com/in/aminshamim/](https://www.linkedin.com/in/aminshamim/)
- 🐙 GitHub: [@aminshamim](https://github.com/aminshamim)

---
PRs and issues welcome!
