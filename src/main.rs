/*!
 * TagCache - Lightweight, sharded, tag-aware in-memory cache server
 *
 * Author: Md. Aminul Islam Sarker <aminshamim@gmail.com>
 * GitHub: https://github.com/aminshamim/tagcache
 * LinkedIn: https://www.linkedin.com/in/aminshamim/
 *
 * This file contains the main server implementation with detailed comments for Rust beginners.
 * The goal of these comments is to explain: types, ownership, concurrency primitives,
 * async runtime usage, data model, and protocol handling.
 */

use axum::{routing::{get, post}, Json, Router, extract::{DefaultBodyLimit, Path, Query, FromRequestParts, State}, response::Json as ResponseJson, http::{request::Parts, StatusCode}}; // Axum web framework imports for routing & JSON
use serde::{Deserialize, Serialize}; // Serde for (de)serialization of JSON payloads
use std::{sync::Arc, sync::atomic::{AtomicU8, AtomicU64, AtomicUsize, Ordering::Relaxed}, time::{Duration, Instant, SystemTime, UNIX_EPOCH}, env}; // Arc = thread-safe reference counting; atomics for lock-free counters
use clap::{Parser, Subcommand}; // Command line argument parsing
use axum::response::{Html, IntoResponse};
use axum::http::{header, Uri, Method, StatusCode as HttpStatusCode};
use sysinfo::{System}; // System info for CPU monitoring

// The dashboard is embedded from app/dist/. build.rs creates that folder when it is missing,
// so a build without the UI still compiles and serves the fallback page below.
#[cfg(feature = "embed-ui")]
mod embedded_assets {
    use rust_embed::RustEmbed;

    #[derive(RustEmbed)]
    #[folder = "app/dist/"]
    pub struct Assets;
}

// Static file handler for the web UI
async fn static_handler(method: Method, uri: Uri) -> impl IntoResponse {
    // Only handle GET requests for static files and SPA routing
    if method != Method::GET {
        return (HttpStatusCode::METHOD_NOT_ALLOWED, "Method not allowed").into_response();
    }

    let path = uri.path().trim_start_matches('/');

    if path.is_empty() || path == "index.html" {
        return serve_index_html().into_response();
    }

    #[cfg(feature = "embed-ui")]
    {
        match embedded_assets::Assets::get(path) {
            Some(content) => {
                let mime = mime_guess::from_path(path).first_or_octet_stream();
                let headers = [
                    (header::CONTENT_TYPE, mime.as_ref()),
                    (header::CACHE_CONTROL, "public, max-age=31536000"),
                ];
                return (headers, content.data).into_response();
            }
            None => return serve_index_html().into_response(),
        }
    }

    #[cfg(not(feature = "embed-ui"))]
    {
        serve_index_html().into_response()
    }
}

fn serve_index_html() -> Html<std::borrow::Cow<'static, [u8]>> {
    #[cfg(feature = "embed-ui")]
    {
        if let Some(content) = embedded_assets::Assets::get("index.html") {
            return Html(content.data);
        }
    }

    // Fallback UI when assets are not embedded
    let fallback_html = r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>TagCache Server</title>
    <style>
        body { font-family: Arial, sans-serif; margin: 40px; background: #f5f5f5; }
        .container { max-width: 800px; margin: 0 auto; background: white; padding: 30px; border-radius: 8px; box-shadow: 0 2px 4px rgba(0,0,0,0.1); }
        h1 { color: #333; border-bottom: 2px solid #007acc; padding-bottom: 10px; }
        .status { background: #e8f5e8; padding: 15px; border-radius: 4px; margin: 20px 0; }
        .endpoint { background: #f0f0f0; padding: 10px; margin: 10px 0; border-radius: 4px; font-family: monospace; }
        .method { color: #007acc; font-weight: bold; }
    </style>
</head>
<body>
    <div class="container">
        <h1>🚀 TagCache Server</h1>
        <div class="status">
            <strong>✓ Server is running!</strong><br>
            The TagCache server is operational and ready to handle requests.
            This binary was built without the web dashboard.
        </div>

        <h2>API Endpoints</h2>
        <div class="endpoint"><span class="method">GET</span> /health - Health check (no auth)</div>
        <div class="endpoint"><span class="method">GET</span> /stats - Server statistics</div>
        <div class="endpoint"><span class="method">POST</span> /put - Store key-value data</div>
        <div class="endpoint"><span class="method">POST</span> /add - Atomically add key-value data (fails if exists)</div>
        <div class="endpoint"><span class="method">POST</span> /incr - Atomically increment numeric value</div>
        <div class="endpoint"><span class="method">POST</span> /decr - Atomically decrement numeric value</div>
        <div class="endpoint"><span class="method">GET</span> /get/:key - Retrieve data</div>
        <div class="endpoint"><span class="method">POST</span> /invalidate/tags - Invalidate by tags</div>
        <div class="endpoint"><span class="method">POST</span> /flush - Remove everything</div>

        <h2>Authentication</h2>
        <p>All endpoints except <code>/health</code> and <code>/system</code> use HTTP Basic Auth or a Bearer token from <code>POST /auth/login</code>.</p>
        <p>The default credentials are <code>admin</code> / <code>password</code>. Change them in production!</p>

        <h2>TCP Protocol</h2>
        <p>Tab-delimited line protocol on the TCP port (default 1984). It is not authenticated.</p>
        <p>Commands: PUT, ADD, INCR, DECR, GET, DEL, INV_TAG, INV_TAGS_ANY, INV_TAGS_ALL, INV_KEYS, KEYS_BY_TAG, STATS, FLUSH</p>

        <h2>Redis Protocol</h2>
        <p>Redis clients can connect to the Redis-compatible port (default 6379) for string commands such as GET, SET, DEL, INCR, EXPIRE and TTL. Authenticate with <code>AUTH</code>.</p>

        <h2>Documentation</h2>
        <p>Visit <a href="https://github.com/aminshamim/tagcache">github.com/aminshamim/tagcache</a> for complete documentation.</p>
    </div>
</body>
</html>"#;

    Html(fallback_html.as_bytes().into())
}

use dashmap::DashMap; // Concurrent hash map (lock sharded) for high concurrency
use dashmap::mapref::entry::Entry as MapEntry; // Entry API: holds the slot's lock for atomic check-and-update
use smallvec::SmallVec; // Optimized small vector that stores small number of elements inline (avoids heap for few tags)
use tokio::time; // Tokio timing utilities (interval)
use ahash::{RandomState}; // Fast hashing state for shard selection and the hash maps
use std::collections::HashSet;
use std::io::Write as _; // write!() into Vec<u8> response buffers
use tower_http::cors::{CorsLayer}; // CORS middleware for HTTP
use tracing::{info, warn}; // Structured logging (level comes from RUST_LOG or [logging] level)
use parking_lot::RwLock; // Faster, simpler lock vs std::sync (not poisonable)
use tokio::net::{TcpListener, TcpStream}; // Async TCP server primitives
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader}; // Async buffered IO extensions
use rand::{RngExt, distr::Alphanumeric};

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use std::path::PathBuf;
use std::fs;

// =============================
// CONFIGURATION MANAGEMENT
// =============================
// Every section has `#[serde(default)]`, so a config file only needs the values it changes.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerConfig {
    pub bind_address: std::net::IpAddr, // interface all three listeners bind to (0.0.0.0 = every interface)
    pub http_port: u16,
    pub tcp_port: u16,
    pub redis_port: u16, // Redis-compatible (RESP) listener; 0 = disabled
    pub num_shards: usize,
    pub cleanup_interval_seconds: u64,
    pub allowed_origin: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AuthConfig {
    pub username: String,
    pub password: String,
    pub token_lifetime_seconds: u64, // 0 = tokens never expire
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CacheConfig {
    pub default_ttl_seconds: u64, // applied when a write carries no TTL; 0 = no default
    pub max_tags_per_entry: usize,
    pub max_key_length: usize,   // bytes; also the limit for one tag
    pub max_value_length: usize, // bytes
    pub max_memory_mb: u64,      // evict (or refuse writes) above this much stored data; 0 = no limit
    pub eviction_policy: String, // what to remove at the limit: see EvictionPolicy
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LoggingConfig {
    pub level: String,        // used when RUST_LOG is not set
    pub format: String,       // "pretty" (human readable) or "json"
    pub file: Option<String>, // append logs here instead of stdout
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PerformanceConfig {
    pub tcp_nodelay: bool,
    pub tcp_keepalive_seconds: u64,
    pub max_connections: usize, // concurrent TCP protocol connections
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SecurityConfig {
    pub require_auth: bool,              // HTTP API and Redis port
    pub tcp_require_auth: bool,          // TagCache TCP protocol: connections must send AUTH first (off by default)
    pub rate_limit_per_minute: u64,      // reserved: parsed but not enforced
    pub allowed_ips: Option<Vec<String>>, // reserved: parsed but not enforced
}

// One member of a cluster. `host` is what clients and the other nodes connect to.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ClusterNode {
    pub name: String,
    pub host: String,
    pub http_port: u16,
    pub tcp_port: u16,
    pub redis_port: u16,
}

impl Default for ClusterNode {
    fn default() -> Self {
        let ports = ServerConfig::default();
        Self { name: String::new(), host: "127.0.0.1".into(), http_port: ports.http_port, tcp_port: ports.tcp_port, redis_port: ports.redis_port }
    }
}

// [cluster]: several servers sharing the keys. Off while `nodes` is empty. See the CLUSTER section.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ClusterConfig {
    pub node: String,   // this server's name in `nodes`
    pub secret: String, // shared by all nodes; authenticates node-to-node requests
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub nodes: Vec<ClusterNode>, // every node, in the same order on every node
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TagCacheConfig {
    pub server: ServerConfig,
    pub authentication: AuthConfig,
    pub cache: CacheConfig,
    pub logging: LoggingConfig,
    pub performance: PerformanceConfig,
    pub security: SecurityConfig,
    pub cluster: ClusterConfig,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self { bind_address: std::net::Ipv4Addr::UNSPECIFIED.into(), http_port: 8888, tcp_port: 1984, redis_port: 6379, num_shards: 16, cleanup_interval_seconds: 60, allowed_origin: None }
    }
}

impl Default for AuthConfig {
    fn default() -> Self {
        Self { username: "admin".to_string(), password: "password".to_string(), token_lifetime_seconds: 3600 }
    }
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self { default_ttl_seconds: 0, max_tags_per_entry: 100, max_key_length: 1024, max_value_length: 1048576, max_memory_mb: 0, eviction_policy: "allkeys-lru".into() }
    }
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self { level: "info".to_string(), format: "pretty".to_string(), file: None }
    }
}

impl Default for PerformanceConfig {
    fn default() -> Self {
        Self { tcp_nodelay: true, tcp_keepalive_seconds: 7200, max_connections: 10000 }
    }
}

impl Default for SecurityConfig {
    fn default() -> Self {
        Self { require_auth: true, tcp_require_auth: false, rate_limit_per_minute: 0, allowed_ips: None }
    }
}

impl TagCacheConfig {
    /// Get the default configuration file path
    pub fn default_config_path() -> PathBuf {
        // An explicit path wins (services and containers set this)
        if let Ok(path) = env::var("TAGCACHE_CONFIG") {
            if !path.is_empty() {
                return PathBuf::from(path);
            }
        }

        // Try current directory first, then user config dir
        let current_dir_config = PathBuf::from("tagcache.conf");
        if current_dir_config.exists() {
            return current_dir_config;
        }

        // Check user config directory
        if let Some(config_dir) = dirs::config_dir() {
            let user_config = config_dir.join("tagcache").join("tagcache.conf");
            if user_config.exists() {
                return user_config;
            }
        }

        // Default to current directory
        current_dir_config
    }

    /// Read the file exactly as written (no environment overrides). A missing file means
    /// defaults; we try to write them out, but a read-only location is not an error.
    pub fn read_file<P: AsRef<std::path::Path>>(path: P) -> anyhow::Result<Self> {
        let path = path.as_ref();
        if !path.exists() {
            let default_config = Self::default();
            match default_config.save_to_file(path) {
                Ok(()) => println!("Configuration file {} not found, created with defaults", path.display()),
                Err(e) => eprintln!("⚠️  WARNING: could not create {} ({}); using built-in defaults", path.display(), e),
            }
            return Ok(default_config);
        }

        Ok(toml::from_str(&fs::read_to_string(path)?)?)
    }

    /// Effective configuration: file, then environment variable overrides, then validation
    pub fn load_from_file<P: AsRef<std::path::Path>>(path: P) -> anyhow::Result<Self> {
        let mut config = Self::read_file(path)?;
        config.apply_env_overrides();
        config.validate()?;
        Ok(config)
    }

    /// Save configuration to file
    pub fn save_to_file<P: AsRef<std::path::Path>>(&self, path: P) -> anyhow::Result<()> {
        let path = path.as_ref();

        // Create parent directory if it doesn't exist
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }

        fs::write(path, toml::to_string_pretty(self)?)?;
        // The file holds the password in plain text: owner-only access
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
        }
        Ok(())
    }

    /// Validate configuration values
    fn validate(&self) -> anyhow::Result<()> {
        // Validate ports (avoid privileged ports; this also rejects 0)
        if self.server.http_port < 1024 {
            anyhow::bail!(
                "HTTP port {} is a privileged port (< 1024). Please use a port >= 1024 for safety.",
                self.server.http_port
            );
        }

        if self.server.tcp_port < 1024 {
            anyhow::bail!(
                "TCP port {} is a privileged port (< 1024). Please use a port >= 1024 for safety.",
                self.server.tcp_port
            );
        }

        if self.server.http_port == self.server.tcp_port {
            anyhow::bail!("HTTP port and TCP port are the same ({}). They must differ.", self.server.http_port);
        }

        // The Redis-compatible port is optional (0 = disabled)
        let redis_port = self.server.redis_port;
        if redis_port != 0 && (redis_port < 1024 || redis_port == self.server.http_port || redis_port == self.server.tcp_port) {
            anyhow::bail!("Redis port {} must be 0 (disabled) or an unprivileged port different from the HTTP and TCP ports", redis_port);
        }

        if self.server.num_shards == 0 {
            anyhow::bail!("Number of shards must be greater than 0");
        }

        if self.server.cleanup_interval_seconds == 0 {
            anyhow::bail!("cleanup_interval_seconds must be greater than 0");
        }

        if !self.cluster.nodes.is_empty() {
            let names: HashSet<&str> = self.cluster.nodes.iter().map(|n| n.name.as_str()).collect();
            if names.len() != self.cluster.nodes.len() || names.contains("") {
                anyhow::bail!("cluster.nodes: every node needs a unique, non-empty name");
            }
            if !names.contains(self.cluster.node.as_str()) {
                anyhow::bail!("cluster.node is '{}', which is not one of cluster.nodes ({}). Set it to this server's name.",
                    self.cluster.node, self.cluster.nodes.iter().map(|n| n.name.as_str()).collect::<Vec<_>>().join(", "));
            }
            if self.cluster.secret.len() < 16 {
                anyhow::bail!("cluster.secret must be at least 16 characters and the same on every node (it authenticates node-to-node requests)");
            }
        }
        if EvictionPolicy::parse(&self.cache.eviction_policy).is_none() {
            anyhow::bail!("Unknown cache.eviction_policy '{}'. Use one of: {}", self.cache.eviction_policy, EvictionPolicy::names().join(", "));
        }
        if self.cache.max_key_length == 0 {
            anyhow::bail!("max_key_length must be greater than 0");
        }

        if self.cache.max_value_length == 0 {
            anyhow::bail!("max_value_length must be greater than 0");
        }

        if self.performance.max_connections == 0 {
            anyhow::bail!("max_connections must be greater than 0");
        }

        if self.logging.format != "pretty" && self.logging.format != "json" {
            anyhow::bail!("logging.format must be \"pretty\" or \"json\", got \"{}\"", self.logging.format);
        }

        if self.authentication.token_lifetime_seconds == 0 {
            eprintln!("⚠️  WARNING: Token lifetime is 0 seconds. Tokens will never expire!");
        }

        if self.security.rate_limit_per_minute != 0 || self.security.allowed_ips.is_some() {
            eprintln!("⚠️  WARNING: security.rate_limit_per_minute and security.allowed_ips are not enforced by this version. Use a firewall or reverse proxy.");
        }

        Ok(())
    }

    /// Apply environment variable overrides
    fn apply_env_overrides(&mut self) {
        fn env_parse<T: std::str::FromStr>(names: &[&str]) -> Option<T> {
            names.iter().find_map(|n| env::var(n).ok()).and_then(|v| v.parse().ok())
        }

        // Server overrides (TC_* names are the legacy spellings)
        if let Some(r) = env_parse(&["TCP_REQUIRE_AUTH"]) { self.security.tcp_require_auth = r; }
        if let Some(a) = env_parse(&["BIND_ADDRESS"]) { self.server.bind_address = a; }
        if let Some(p) = env_parse(&["PORT", "TC_HTTP_PORT"]) { self.server.http_port = p; }
        if let Some(p) = env_parse(&["TCP_PORT", "TC_TCP_PORT"]) { self.server.tcp_port = p; }
        if let Some(p) = env_parse(&["REDIS_PORT"]) { self.server.redis_port = p; }
        if let Some(s) = env_parse(&["NUM_SHARDS", "TC_NUM_SHARDS"]) { self.server.num_shards = s; }
        if let Some(s) = env_parse(&["CLEANUP_INTERVAL_SECONDS"]) { self.server.cleanup_interval_seconds = s; }
        if let Some(mb) = env_parse(&["MAX_MEMORY_MB"]) { self.cache.max_memory_mb = mb; }
        if let Ok(policy) = env::var("EVICTION_POLICY") { self.cache.eviction_policy = policy; }

        // Cluster overrides. CLUSTER_NODES="a=10.0.0.1,b=10.0.0.2:8888:1984:6379" (name=host[:http[:tcp[:redis]]])
        if let Ok(name) = env::var("CLUSTER_NODE") { self.cluster.node = name; }
        if let Ok(secret) = env::var("CLUSTER_SECRET") { self.cluster.secret = secret; }
        if let Ok(list) = env::var("CLUSTER_NODES") {
            self.cluster.nodes = list.split(',').map(str::trim).filter(|item| !item.is_empty()).filter_map(|item| {
                let (name, address) = item.split_once('=')?;
                let mut parts = address.split(':');
                let mut node = ClusterNode { name: name.trim().to_string(), host: parts.next()?.to_string(), ..Default::default() };
                if let Some(port) = parts.next() { node.http_port = port.parse().ok()?; }
                if let Some(port) = parts.next() { node.tcp_port = port.parse().ok()?; }
                if let Some(port) = parts.next() { node.redis_port = port.parse().ok()?; }
                Some(node)
            }).collect();
        }

        // Auth overrides
        if let Ok(username) = env::var("TAGCACHE_USERNAME") {
            self.authentication.username = username;
        }

        if let Ok(password) = env::var("TAGCACHE_PASSWORD") {
            self.authentication.password = password;
        }

        // Other overrides
        if let Ok(origin) = env::var("ALLOWED_ORIGIN") {
            self.server.allowed_origin = Some(origin);
        }
    }

    /// How often the sweeper runs. CLEANUP_INTERVAL_MS (legacy TC_SWEEP_INTERVAL_MS) allows
    /// sub-second sweeps; otherwise the configured seconds apply.
    fn cleanup_interval(&self) -> Duration {
        ["CLEANUP_INTERVAL_MS", "TC_SWEEP_INTERVAL_MS"].iter()
            .find_map(|n| env::var(n).ok())
            .and_then(|v| v.parse::<u64>().ok())
            .map(|ms| Duration::from_millis(ms.max(1)))
            .unwrap_or(Duration::from_secs(self.server.cleanup_interval_seconds))
    }

    /// Update authentication credentials and save to file
    pub fn update_auth(&mut self, username: Option<String>, password: Option<String>, config_path: &std::path::Path) -> anyhow::Result<()> {
        if let Some(u) = username {
            self.authentication.username = u;
        }
        if let Some(p) = password {
            self.authentication.password = p;
        }
        self.save_to_file(config_path)?;
        Ok(())
    }
}

// =============================
// CLI COMMAND DEFINITIONS
// =============================
#[derive(Parser)]
#[command(name = "tagcache")]
#[command(about = "TagCache - Lightweight, sharded, tag-aware in-memory cache server")]
#[command(version = env!("CARGO_PKG_VERSION"))]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,

    /// Server host for client commands
    #[arg(long, default_value = "localhost")]
    host: String,

    /// Server HTTP port for client commands
    #[arg(long, short = 'p', default_value = "8888")]
    port: u16,

    /// Authentication username
    #[arg(long, short = 'u', env = "TAGCACHE_USERNAME")]
    username: Option<String>,

    /// Authentication password
    #[arg(long, env = "TAGCACHE_PASSWORD", hide_env_values = true)]
    password: Option<String>,

    /// Authentication token
    #[arg(long, short = 't', env = "TAGCACHE_TOKEN", hide_env_values = true)]
    token: Option<String>,
}

#[derive(Subcommand)]
enum Commands {
    /// Start the TagCache server
    Server,

    /// Store a key-value pair with optional tags
    Put {
        /// The cache key
        key: String,
        /// The value to store
        value: String,
        /// Comma-separated list of tags
        #[arg(long, short)]
        tags: Option<String>,
        /// TTL in milliseconds
        #[arg(long)]
        ttl_ms: Option<u64>,
    },

    /// Atomically add a key-value pair (fails if key exists)
    Add {
        /// The cache key
        key: String,
        /// The value to store
        value: String,
        /// Comma-separated list of tags
        #[arg(long, short)]
        tags: Option<String>,
        /// TTL in milliseconds
        #[arg(long)]
        ttl_ms: Option<u64>,
    },

    /// Atomically increment a numeric value (creates if not exists)
    Increment {
        /// The cache key
        key: String,
        /// Amount to increment by (default: 1)
        #[arg(long, short, default_value = "1")]
        by: i64,
        /// Comma-separated list of tags
        #[arg(long, short)]
        tags: Option<String>,
        /// TTL in milliseconds
        #[arg(long)]
        ttl_ms: Option<u64>,
    },

    /// Atomically decrement a numeric value (creates if not exists)
    Decrement {
        /// The cache key
        key: String,
        /// Amount to decrement by (default: 1)
        #[arg(long, short, default_value = "1")]
        by: i64,
        /// Comma-separated list of tags
        #[arg(long, short)]
        tags: Option<String>,
        /// TTL in milliseconds
        #[arg(long)]
        ttl_ms: Option<u64>,
    },

    /// Get operations
    Get {
        #[command(subcommand)]
        get_command: GetCommands,
    },

    /// Flush operations
    Flush {
        #[command(subcommand)]
        flush_command: FlushCommands,
    },

    /// Show server statistics
    Stats,

    /// Show server status/health
    Status,

    /// Show server health check
    Health,

    /// Restart server (if running as service)
    Restart,

    /// Change password
    ChangePassword {
        /// New password
        new_password: String,
    },

    /// Reset to default credentials (admin/password)
    ResetCredentials,

    /// Run as an MCP server on stdin/stdout so AI agents (Claude Code, Codex, Cursor, VS Code, ...)
    /// can read and manage the cache at --host/--port
    Mcp {
        /// Only offer the tools that read (get, search, stats)
        #[arg(long, env = "TAGCACHE_MCP_READ_ONLY")]
        read_only: bool,
    },

    /// Configuration management
    Config {
        #[command(subcommand)]
        config_command: ConfigCommands,
    },
}

#[derive(Subcommand)]
enum ConfigCommands {
    /// Show current configuration
    Show {
        /// Configuration file path (default: auto-detect)
        #[arg(long, short)]
        config: Option<String>,
    },
    /// Set a configuration value
    Set {
        /// Configuration key (e.g., "authentication.password")
        key: String,
        /// Configuration value
        value: String,
        /// Configuration file path (default: auto-detect)
        #[arg(long, short)]
        config: Option<String>,
    },
    /// Reset configuration to defaults
    Reset {
        /// Configuration file path (default: auto-detect)
        #[arg(long, short)]
        config: Option<String>,
    },
    /// Show configuration file path
    Path,
}

#[derive(Subcommand)]
enum GetCommands {
    /// Get value by key
    Key { key: String },
    /// Get keys by tags
    Tag { tags: String },
}

#[derive(Subcommand)]
enum FlushCommands {
    /// Flush specific key
    Key { key: String },
    /// Flush by tags
    Tag { tags: String },
    /// Flush all entries
    All,
}

// =============================
// CLI CLIENT IMPLEMENTATION
// =============================
struct TagCacheClient {
    base_url: String,
    client: reqwest::Client,
    auth_header: Option<String>,
}

impl TagCacheClient {
    fn new(host: &str, port: u16) -> Self {
        Self {
            base_url: format!("http://{}:{}", host, port),
            client: reqwest::Client::new(),
            auth_header: None,
        }
    }

    fn with_auth(mut self, username: Option<String>, password: Option<String>, token: Option<String>) -> Self {
        if let Some(token) = token {
            self.auth_header = Some(format!("Bearer {}", token));
        } else if let (Some(username), Some(password)) = (username, password) {
            let credentials = base64::engine::general_purpose::STANDARD
                .encode(format!("{}:{}", username, password));
            self.auth_header = Some(format!("Basic {}", credentials));
        }
        self
    }

    async fn put(&self, key: &str, value: &str, tags: Option<&str>, ttl_ms: Option<u64>) -> anyhow::Result<()> {
        let tags_vec: Vec<String> = if let Some(tags) = tags {
            tags.split(',').map(|s| s.trim().to_string()).collect()
        } else {
            Vec::new()
        };

        let payload = serde_json::json!({
            "key": key,
            "value": value,
            "tags": tags_vec,
            "ttl_ms": ttl_ms
        });

        let mut request = self.client.post(&format!("{}/put", self.base_url));
        if let Some(auth) = &self.auth_header {
            request = request.header("Authorization", auth);
        }

        let response = request.json(&payload).send().await?;

        if response.status().is_success() {
            println!("✓ Successfully stored key '{}' with value '{}'", key, value);
            if let Some(tags) = tags {
                println!("  Tags: {}", tags);
            }
            if let Some(ttl) = ttl_ms {
                println!("  TTL: {}ms", ttl);
            }
        } else {
            let error_text = response.text().await?;
            anyhow::bail!("Failed to store key: {}", error_text);
        }

        Ok(())
    }

    async fn add(&self, key: &str, value: &str, tags: Option<&str>, ttl_ms: Option<u64>) -> anyhow::Result<()> {
        let tags_vec: Vec<String> = if let Some(tags) = tags {
            tags.split(',').map(|s| s.trim().to_string()).collect()
        } else {
            Vec::new()
        };

        let payload = serde_json::json!({
            "key": key,
            "value": value,
            "tags": tags_vec,
            "ttl_ms": ttl_ms
        });

        let mut request = self.client.post(&format!("{}/add", self.base_url));
        if let Some(auth) = &self.auth_header {
            request = request.header("Authorization", auth);
        }

        let response = request.json(&payload).send().await?;

        if response.status().is_success() {
            let json: serde_json::Value = response.json().await?;
            if let Some(added) = json.get("added").and_then(|a| a.as_bool()) {
                if added {
                    println!("✓ Successfully added key '{}' with value '{}'", key, value);
                    if let Some(tags) = tags {
                        println!("  Tags: {}", tags);
                    }
                    if let Some(ttl) = ttl_ms {
                        println!("  TTL: {}ms", ttl);
                    }
                } else {
                    println!("✗ Key '{}' already exists - add operation failed", key);
                }
            }
        } else {
            let error_text = response.text().await?;
            anyhow::bail!("Failed to add key: {}", error_text);
        }

        Ok(())
    }

    async fn increment(&self, key: &str, by: i64, tags: Option<&str>, ttl_ms: Option<u64>) -> anyhow::Result<()> {
        let tags_vec: Vec<String> = if let Some(tags) = tags {
            tags.split(',').map(|s| s.trim().to_string()).collect()
        } else {
            Vec::new()
        };

        let payload = serde_json::json!({
            "key": key,
            "by": by,
            "tags": if tags_vec.is_empty() { None } else { Some(tags_vec) },
            "ttl_ms": ttl_ms
        });

        let mut request = self.client.post(&format!("{}/incr", self.base_url));
        if let Some(auth) = &self.auth_header {
            request = request.header("Authorization", auth);
        }

        let response = request.json(&payload).send().await?;

        if response.status().is_success() {
            let json: serde_json::Value = response.json().await?;
            if let Some(ok) = json.get("ok").and_then(|o| o.as_bool()) {
                if ok {
                    if let Some(value) = json.get("value").and_then(|v| v.as_i64()) {
                        println!("✓ Successfully incremented key '{}' by {} to {}", key, by, value);
                        if let Some(tags) = tags {
                            println!("  Tags: {}", tags);
                        }
                        if let Some(ttl) = ttl_ms {
                            println!("  TTL: {}ms", ttl);
                        }
                    }
                } else if let Some(error) = json.get("error").and_then(|e| e.as_str()) {
                    println!("✗ Increment failed: {}", error);
                }
            }
        } else {
            let error_text = response.text().await?;
            anyhow::bail!("Failed to increment key: {}", error_text);
        }

        Ok(())
    }

    async fn decrement(&self, key: &str, by: i64, tags: Option<&str>, ttl_ms: Option<u64>) -> anyhow::Result<()> {
        let tags_vec: Vec<String> = if let Some(tags) = tags {
            tags.split(',').map(|s| s.trim().to_string()).collect()
        } else {
            Vec::new()
        };

        let payload = serde_json::json!({
            "key": key,
            "by": by,
            "tags": if tags_vec.is_empty() { None } else { Some(tags_vec) },
            "ttl_ms": ttl_ms
        });

        let mut request = self.client.post(&format!("{}/decr", self.base_url));
        if let Some(auth) = &self.auth_header {
            request = request.header("Authorization", auth);
        }

        let response = request.json(&payload).send().await?;

        if response.status().is_success() {
            let json: serde_json::Value = response.json().await?;
            if let Some(ok) = json.get("ok").and_then(|o| o.as_bool()) {
                if ok {
                    if let Some(value) = json.get("value").and_then(|v| v.as_i64()) {
                        println!("✓ Successfully decremented key '{}' by {} to {}", key, by, value);
                        if let Some(tags) = tags {
                            println!("  Tags: {}", tags);
                        }
                        if let Some(ttl) = ttl_ms {
                            println!("  TTL: {}ms", ttl);
                        }
                    }
                } else if let Some(error) = json.get("error").and_then(|e| e.as_str()) {
                    println!("✗ Decrement failed: {}", error);
                }
            }
        } else {
            let error_text = response.text().await?;
            anyhow::bail!("Failed to decrement key: {}", error_text);
        }

        Ok(())
    }

    async fn get_key(&self, key: &str) -> anyhow::Result<()> {
        // Build the URL from path segments so keys containing '/', '?' or spaces are escaped
        let mut url = reqwest::Url::parse(&self.base_url)?;
        url.path_segments_mut().map_err(|_| anyhow::anyhow!("invalid server URL"))?.extend(["get", key]);
        let mut request = self.client.get(url);
        if let Some(auth) = &self.auth_header {
            request = request.header("Authorization", auth);
        }

        let response = request.send().await?;

        if response.status().is_success() {
            let json: serde_json::Value = response.json().await?;
            if let Some(value) = json.get("value") {
                println!("Key: {}", key);
                println!("Value: {}", value.as_str().unwrap_or(""));
            } else if json.get("error").is_some() {
                println!("Key '{}' not found", key);
            }
        } else {
            println!("Key '{}' not found", key);
        }

        Ok(())
    }

    async fn get_keys_by_tag(&self, tags: &str) -> anyhow::Result<()> {
        let tag_list: Vec<&str> = tags.split(',').map(|s| s.trim()).collect();

        for tag in &tag_list {
            let mut request = self.client.get(&format!("{}/keys-by-tag", self.base_url)).query(&[("tag", tag)]);
            if let Some(auth) = &self.auth_header {
                request = request.header("Authorization", auth);
            }

            let response = request.send().await?;

            if response.status().is_success() {
                let json: serde_json::Value = response.json().await?;
                if let Some(keys) = json.get("keys").and_then(|k| k.as_array()) {
                    println!("Tag '{}' contains {} keys:", tag, keys.len());
                    for key in keys {
                        if let Some(key_str) = key.as_str() {
                            println!("  - {}", key_str);
                        }
                    }
                } else {
                    println!("Tag '{}' has no keys", tag);
                }
            } else {
                println!("Failed to get keys for tag '{}'", tag);
            }
        }

        Ok(())
    }

    async fn flush_key(&self, key: &str) -> anyhow::Result<()> {
        let payload = serde_json::json!({ "key": key });

        let mut request = self.client.post(&format!("{}/invalidate-key", self.base_url));
        if let Some(auth) = &self.auth_header {
            request = request.header("Authorization", auth);
        }

        let response = request.json(&payload).send().await?;

        if response.status().is_success() {
            let json: serde_json::Value = response.json().await?;
            if json.get("success").and_then(|s| s.as_bool()).unwrap_or(false) {
                println!("✓ Successfully flushed key '{}'", key);
            } else {
                println!("Key '{}' was not found", key);
            }
        } else {
            let error_text = response.text().await?;
            anyhow::bail!("Failed to flush key: {}", error_text);
        }

        Ok(())
    }

    async fn flush_tags(&self, tags: &str) -> anyhow::Result<()> {
        let tag_list: Vec<String> = tags.split(',').map(|s| s.trim().to_string()).collect();
        let payload = serde_json::json!({ "tags": tag_list, "mode": "any" });

        let mut request = self.client.post(&format!("{}/invalidate/tags", self.base_url));
        if let Some(auth) = &self.auth_header {
            request = request.header("Authorization", auth);
        }

        let response = request.json(&payload).send().await?;

        if response.status().is_success() {
            let json: serde_json::Value = response.json().await?;
            if let Some(count) = json.get("count").and_then(|c| c.as_u64()) {
                println!("✓ Successfully flushed {} entries with tags: {}", count, tags);
            }
        } else {
            let error_text = response.text().await?;
            anyhow::bail!("Failed to flush tags: {}", error_text);
        }

        Ok(())
    }

    async fn flush_all(&self) -> anyhow::Result<()> {
        let mut request = self.client.post(&format!("{}/flush", self.base_url));
        if let Some(auth) = &self.auth_header {
            request = request.header("Authorization", auth);
        }

        let response = request.send().await?;

        if response.status().is_success() {
            let json: serde_json::Value = response.json().await?;
            if let Some(count) = json.get("count").and_then(|c| c.as_u64()) {
                println!("✓ Successfully flushed all {} entries from cache", count);
            }
        } else {
            let error_text = response.text().await?;
            anyhow::bail!("Failed to flush cache: {}", error_text);
        }

        Ok(())
    }

    async fn stats(&self) -> anyhow::Result<()> {
        let mut request = self.client.get(&format!("{}/stats", self.base_url));
        if let Some(auth) = &self.auth_header {
            request = request.header("Authorization", auth);
        }

        let response = request.send().await?;

        if response.status().is_success() {
            let json: serde_json::Value = response.json().await?;

            println!("TagCache Statistics:");
            println!("==================");
            if let Some(hits) = json.get("hits") {
                println!("Hits: {}", hits);
            }
            if let Some(misses) = json.get("misses") {
                println!("Misses: {}", misses);
            }
            if let Some(puts) = json.get("puts") {
                println!("Puts: {}", puts);
            }
            if let Some(invalidations) = json.get("invalidations") {
                println!("Invalidations: {}", invalidations);
            }
            if let Some(hit_ratio) = json.get("hit_ratio") {
                println!("Hit Ratio: {:.2}%", hit_ratio.as_f64().unwrap_or(0.0) * 100.0);
            }
            if let Some(items) = json.get("items") {
                println!("Total Items: {}", items);
            }
            if let Some(bytes) = json.get("bytes") {
                println!("Total Bytes: {}", bytes);
            }
            if let Some(tags) = json.get("tags") {
                println!("Total Tags: {}", tags);
            }
            if let Some(shards) = json.get("shard_count") {
                println!("Shards: {}", shards);
            }
        } else {
            anyhow::bail!("Failed to get stats: {}", response.status());
        }

        Ok(())
    }

    async fn health(&self) -> anyhow::Result<()> {
        let response = self.client.get(&format!("{}/health", self.base_url)).send().await?;

        if response.status().is_success() {
            let json: serde_json::Value = response.json().await?;
            println!("Health Check: ✓ OK");
            if let Some(time) = json.get("time") {
                println!("Server Time: {}", time);
            }
        } else {
            anyhow::bail!("Health check failed: {}", response.status());
        }

        Ok(())
    }

    async fn status(&self) -> anyhow::Result<()> {
        // Try to connect to both HTTP and TCP ports
        println!("TagCache Server Status:");
        println!("=====================");

        // Check HTTP endpoint
        match self.client.get(&format!("{}/health", self.base_url)).send().await {
            Ok(response) if response.status().is_success() => {
                println!("HTTP Server: ✓ Running on {}", self.base_url);
            }
            _ => {
                println!("HTTP Server: ✗ Not responding on {}", self.base_url);
            }
        }

        // Try to get stats for more detailed status
        match self.stats().await {
            Ok(_) => {},
            Err(_) => {
                println!("Note: Could not retrieve detailed statistics (authentication may be required)");
            }
        }

        Ok(())
    }

    async fn restart(&self) -> anyhow::Result<()> {
        println!("Restart functionality depends on your deployment method:");
        println!("  • Homebrew service: brew services restart tagcache");
        println!("  • Systemd: sudo systemctl restart tagcache");
        println!("  • Docker: docker restart <container_name>");
        println!("  • Process manager: depends on your setup");
        Ok(())
    }

    async fn change_password(&self, new_password: &str) -> anyhow::Result<()> {
        let payload = serde_json::json!({ "new_password": new_password });

        let mut request = self.client.post(&format!("{}/auth/change_password", self.base_url));
        if let Some(auth) = &self.auth_header {
            request = request.header("Authorization", auth);
        }

        let response = request.json(&payload).send().await?;

        if response.status().is_success() {
            let json: serde_json::Value = response.json().await?;
            if json.get("success").and_then(|s| s.as_bool()).unwrap_or(false) {
                println!("✓ Password changed successfully");
                println!("The new password is: {}", new_password);
            } else {
                anyhow::bail!("Failed to change password");
            }
        } else {
            let error_text = response.text().await?;
            anyhow::bail!("Failed to change password: {}", error_text);
        }

        Ok(())
    }

    async fn reset_credentials(&self) -> anyhow::Result<()> {
        let mut request = self.client.post(&format!("{}/auth/reset", self.base_url));
        if let Some(auth) = &self.auth_header {
            request = request.header("Authorization", auth);
        }

        let response = request.send().await?;

        if response.status().is_success() {
            let json: serde_json::Value = response.json().await?;
            if json.get("success").and_then(|s| s.as_bool()).unwrap_or(false) {
                println!("✓ Credentials reset to defaults");
                println!("Username: admin");
                println!("Password: password");
            } else {
                anyhow::bail!("Failed to reset credentials");
            }
        } else {
            let error_text = response.text().await?;
            anyhow::bail!("Failed to reset credentials: {}", error_text);
        }

        Ok(())
    }
}

// =============================
// DATA MODEL TYPES
// =============================
// We wrap keys in a newtype Key for type safety + trait impls. The text lives in an Arc<str>,
// so the copies held by the tag index share one allocation and cloning never allocates.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Key(Arc<str>);

// Same idea for Tag — improves clarity and prevents mixing strings accidentally.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Tag(Arc<str>);

impl Key {
    pub fn new<S: AsRef<str>>(s: S) -> Self { Key(Arc::from(s.as_ref())) }
    pub fn as_str(&self) -> &str { &self.0 }
}

impl Tag {
    pub fn new<S: AsRef<str>>(s: S) -> Self { Tag(Arc::from(s.as_ref())) }
    pub fn as_str(&self) -> &str { &self.0 }
}

// Borrow<str> lets the maps be probed with a plain &str (no allocation on the GET path).
// Sound because the derived Hash/Eq of the newtypes are exactly those of str.
impl std::borrow::Borrow<str> for Key { fn borrow(&self) -> &str { &self.0 } }
impl std::borrow::Borrow<str> for Tag { fn borrow(&self) -> &str { &self.0 } }

// =============================
// EVICTION
// With [cache] max_memory_mb set, writes that would go over the limit first remove other keys.
// Which keys is the policy; names and behaviour follow Redis' maxmemory-policy. Like Redis, the
// choice is approximate: a few random keys are sampled and the best candidate among them goes.
// =============================
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum EvictionPolicy { NoEviction, AllKeysLru, AllKeysLfu, AllKeysRandom, VolatileLru, VolatileLfu, VolatileRandom, VolatileTtl }

impl EvictionPolicy {
    const ALL: [(Self, &'static str); 8] = [
        (Self::NoEviction, "noeviction"),          // refuse writes at the limit
        (Self::AllKeysLru, "allkeys-lru"),         // remove the least recently used key (default)
        (Self::AllKeysLfu, "allkeys-lfu"),         // remove the least frequently used key
        (Self::AllKeysRandom, "allkeys-random"),   // remove any key
        (Self::VolatileLru, "volatile-lru"),       // as above, but only among keys that have a TTL
        (Self::VolatileLfu, "volatile-lfu"),
        (Self::VolatileRandom, "volatile-random"),
        (Self::VolatileTtl, "volatile-ttl"),       // remove the key closest to expiring
    ];
    pub fn parse(name: &str) -> Option<Self> { Self::ALL.iter().find(|(_, n)| n.eq_ignore_ascii_case(name.trim())).map(|(p, _)| *p) }
    pub fn name(self) -> &'static str { Self::ALL[self as usize].1 }
    pub fn names() -> Vec<&'static str> { Self::ALL.iter().map(|(_, n)| *n).collect() }
    fn from_u8(n: u8) -> Self { Self::ALL[n as usize % Self::ALL.len()].0 }
    fn volatile_only(self) -> bool { matches!(self, Self::VolatileLru | Self::VolatileLfu | Self::VolatileRandom | Self::VolatileTtl) }
}

// Rough bookkeeping cost of one key (map slot, entry struct) counted against the limit, on top of
// its key, value and tag text.
const ENTRY_OVERHEAD: usize = 160;
// Rough cost of one tag on one key: the tag index slot that points back at the key.
const TAG_OVERHEAD: usize = 48;
const EVICTION_SAMPLES: usize = 5; // Redis' default maxmemory-samples

fn clock_start() -> Instant {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    *START.get_or_init(Instant::now)
}
fn now_ms() -> u64 { clock_start().elapsed().as_millis() as u64 }

// When a key was last read and roughly how often. Atomics, so a GET can update them under the
// map's read lock. Only maintained while an LRU/LFU policy and a memory limit are active.
#[derive(Debug, Default)]
pub struct Touch { at_ms: AtomicU64, freq: AtomicU8 }
impl Clone for Touch {
    fn clone(&self) -> Self { Touch { at_ms: AtomicU64::new(self.at_ms.load(Relaxed)), freq: AtomicU8::new(self.freq.load(Relaxed)) } }
}
impl Touch {
    const INITIAL_FREQ: u8 = 5; // new keys start above zero so they are not evicted immediately (as in Redis)

    #[inline]
    fn record(&self, lfu: bool) {
        let (now, at) = (now_ms(), self.at_ms.load(Relaxed));
        if lfu {
            // Counter loses 1 per idle minute; grows with probability 1/(10*(freq-5)+1), so 255 means "very hot"
            let before = self.freq.load(Relaxed);
            let mut freq = before.saturating_sub((now.saturating_sub(at) / 60_000).min(255) as u8);
            if freq < 255 && rand::rng().random_range(0..freq.saturating_sub(Self::INITIAL_FREQ) as u32 * 10 + 1) == 0 { freq += 1; }
            if freq != before { self.freq.store(freq, Relaxed); }
        }
        // 100 ms resolution: a hot key does not dirty its cache line on every read
        if now.saturating_sub(at) >= 100 { self.at_ms.store(now, Relaxed); }
    }
}

// Represents one cached entry (the stored value + metadata).
#[derive(Debug, Clone)]
pub struct Entry {
    touch: Touch,
    pub value: String,                // The actual cached value
    pub tags: SmallVec<[Tag; 4]>,     // Tags associated with this key (SmallVec keeps up to 4 inline, no heap alloc)
    pub created_at: Instant,          // When the entry was written (for TTL expiration)
    pub ttl: Option<Duration>,        // Optional time-to-live; None = never expires (unless invalidated)
    pub created_system: SystemTime,   // Wall clock creation time
}

impl Entry {
    fn new(value: String, tags: Vec<Tag>, ttl: Option<Duration>) -> Self {
        let created_at = Instant::now();
        let touch = Touch { at_ms: AtomicU64::new(created_at.saturating_duration_since(clock_start()).as_millis() as u64), freq: AtomicU8::new(Touch::INITIAL_FREQ) };
        Entry { touch, value, tags: SmallVec::from_vec(tags), created_at, ttl, created_system: SystemTime::now() }
    }

    // Eviction rank under `policy`: the sampled key with the lowest score is removed.
    // None = this key may not be evicted (volatile policies only touch keys with a TTL).
    fn eviction_score(&self, policy: EvictionPolicy, now: u64) -> Option<u64> {
        if policy.volatile_only() && self.ttl.is_none() { return None; }
        let at = self.touch.at_ms.load(Relaxed);
        Some(match policy {
            EvictionPolicy::AllKeysLru | EvictionPolicy::VolatileLru => at,
            EvictionPolicy::AllKeysLfu | EvictionPolicy::VolatileLfu => {
                let freq = self.touch.freq.load(Relaxed).saturating_sub((now.saturating_sub(at) / 60_000).min(255) as u8);
                ((freq as u64) << 48) | at.min((1 << 48) - 1) // equally rare keys: the older read goes first
            }
            EvictionPolicy::VolatileTtl => self.remaining_ttl_ms().unwrap_or(u64::MAX),
            _ => 0,
        })
    }

    // Helper to check if this entry should be considered expired.
    pub fn is_expired(&self) -> bool {
        self.ttl.is_some_and(|ttl| self.created_at.elapsed() > ttl)
    }

    // Milliseconds left before expiry (None = no TTL).
    pub fn remaining_ttl_ms(&self) -> Option<u64> {
        self.ttl.map(|ttl| ttl.saturating_sub(self.created_at.elapsed()).as_millis() as u64)
    }

    // Wall clock creation time in milliseconds since the Unix epoch.
    pub fn created_ms(&self) -> Option<u64> {
        self.created_system.duration_since(UNIX_EPOCH).ok().map(|d| d.as_millis() as u64)
    }

    fn tag_names(&self) -> Vec<String> {
        self.tags.iter().map(|t| t.as_str().to_string()).collect()
    }
}

// A Shard holds a subset of all keys. Sharding reduces contention: each DashMap already shards internally,
// but we add an outer manual shard layer to control scaling and future distribution strategies.
//
// LOCK ORDER (this is what keeps the cache deadlock-free and the tag index exact):
//   1. the `entries` slot of a key, then
//   2. `tag_to_keys`.
// The tag index is only ever modified while the key's slot in `entries` is locked, and nothing
// may touch `entries` while holding a `tag_to_keys` guard — readers copy the key set out first.
//
// Counters live per shard (requests for different shards never touch the same counter) and the
// struct is cache-line aligned so one shard's counters do not slow down its neighbours.
#[derive(Debug, Default)]
#[repr(align(128))]
pub struct Shard {
    pub entries: DashMap<Key, Entry, RandomState>,                         // Map key -> entry
    pub tag_to_keys: DashMap<Tag, HashSet<Key, RandomState>, RandomState>, // Reverse index: tag -> keys sharing it
    puts: AtomicU64,
    invalidations: AtomicU64,
    count: AtomicUsize,                      // live entries (cheap: entries.len() takes locks)
    pooled: std::sync::atomic::AtomicBool,   // maintain `pool`? only while eviction is on
    pool: parking_lot::Mutex<Vec<Key>>,      // keys to sample eviction candidates from; may hold stale or repeated keys

    bytes: AtomicUsize, // Sum of value lengths, maintained on every write so /stats never scans
}

impl Shard {
    pub fn new() -> Self { Self::default() }

    // Move `key` from the index sets of `old` tags to those of `new` tags.
    // Caller must hold the key's slot in `entries`.
    fn reindex(&self, key: &Key, old: &[Tag], new: &[Tag]) {
        if old == new { return; } // Re-writing a key with the same tags is the common case
        for tag in old.iter().filter(|t| !new.contains(t)) {
            if let MapEntry::Occupied(mut keys) = self.tag_to_keys.entry(tag.clone()) {
                keys.get_mut().remove(key);
                if keys.get().is_empty() { keys.remove(); } // Drop empty tags so the index cannot grow forever
            }
        }
        for tag in new.iter().filter(|t| !old.contains(t)) {
            self.tag_to_keys.entry(tag.clone()).or_default().insert(key.clone());
        }
    }

    // Bytes an entry is charged for: its key, value and tags. Counting only the value would let
    // long keys and many tags grow the cache far past `max_memory_mb` without ever evicting.
    fn weight(key: &Key, entry: &Entry) -> usize {
        key.as_str().len() + entry.value.len() + entry.tags.iter().map(|tag| tag.as_str().len() + TAG_OVERHEAD).sum::<usize>()
    }

    // Write `new` into a slot (vacant or occupied), keeping index and byte counter in step.
    fn store(&self, slot: MapEntry<'_, Key, Entry>, new: Entry) {
        self.bytes.fetch_add(Self::weight(slot.key(), &new), Relaxed);
        match slot {
            MapEntry::Occupied(mut o) => {
                self.reindex(o.key(), &o.get().tags, &new.tags);
                self.bytes.fetch_sub(Self::weight(o.key(), o.get()), Relaxed);
                *o.get_mut() = new;
            }
            MapEntry::Vacant(v) => {
                self.reindex(v.key(), &[], &new.tags);
                let pooled = self.pooled.load(Relaxed).then(|| v.key().clone());
                v.insert(new); // the slot lock is released at the end of this statement...
                self.count.fetch_add(1, Relaxed);
                if let Some(key) = pooled {
                    // ...so the pool lock is never taken while a map lock is held
                    let mut pool = self.pool.lock();
                    pool.push(key);
                    // Deleted and expired keys leave stale pool entries behind. Rebuild once they dominate.
                    // ponytail: O(shard) under the pool lock, amortised over that many inserts; track pool
                    // positions per entry if this pause ever shows up.
                    if pool.len() > 2 * self.count.load(Relaxed) + 1024 { *pool = self.entries.iter().map(|e| e.key().clone()).collect(); }
                }
            }
        }
        self.puts.fetch_add(1, Relaxed);
    }

    // Remove `key` if it exists and `pred` accepts the entry. The check, the index cleanup
    // and the removal happen under the slot lock, so they are atomic.
    fn remove_where(&self, key: Key, pred: impl FnOnce(&Entry) -> bool) -> Option<Entry> {
        let MapEntry::Occupied(o) = self.entries.entry(key) else { return None };
        if !pred(o.get()) { return None; }
        self.reindex(o.key(), &o.get().tags, &[]);
        self.bytes.fetch_sub(Self::weight(o.key(), o.get()), Relaxed);
        self.count.fetch_sub(1, Relaxed);
        Some(o.remove())
    }

    // Copy out the keys indexed under a tag (the index guard is released before returning).
    fn keys_for(&self, tag: &Tag) -> Vec<Key> {
        self.tag_to_keys.get(tag).map(|keys| keys.iter().cloned().collect()).unwrap_or_default()
    }
}

// Overall cache — contains multiple shards plus the limits from the [cache] config section.
// A counter split into cache-line-sized cells, one picked per thread. Reads are the hottest path:
// with a single shared counter every GET drags its cache line from core to core.
#[derive(Debug, Default)]
#[repr(align(128))]
struct CounterCell(AtomicU64);
#[derive(Debug)]
struct StripedCounter([CounterCell; 64]);
impl Default for StripedCounter { fn default() -> Self { Self(std::array::from_fn(|_| CounterCell::default())) } }
impl StripedCounter {
    #[inline]
    fn incr(&self) {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        thread_local! { static CELL: usize = NEXT.fetch_add(1, Relaxed) % 64; }
        self.0[CELL.with(|c| *c)].0.fetch_add(1, Relaxed);
    }
    fn sum(&self) -> u64 { self.0.iter().map(|c| c.0.load(Relaxed)).sum() }
}

#[derive(Debug)]
pub struct Cache {
    pub shards: Vec<Shard>,       // Fixed number of shards selected by hashing the key
    hits: StripedCounter,
    misses: StripedCounter,
    max_memory: AtomicUsize,      // bytes; 0 = no limit. Changeable at runtime (admin panel, CONFIG SET)
    policy: AtomicU8,             // EvictionPolicy
    tracking: AtomicU8,           // what a GET has to record: 0 nothing, 1 last access (LRU), 2 access + frequency (LFU)
    evictions: AtomicU64,
    cluster: std::sync::OnceLock<Arc<Cluster>>, // set once at startup when this server is one node of a cluster
    hasher: RandomState,          // Fast hashing state for shard selection
    limits: CacheConfig,
    default_ttl: Option<Duration>,
}

// Aggregated counters; a snapshot summed over all shards.
#[derive(Debug, Default, Clone)]
pub struct CacheStats {
    pub hits: u64,
    pub misses: u64,
    pub puts: u64,
    pub invalidations: u64,
}

// =============================
// AUTH TYPES
// =============================
#[derive(Clone, Debug)]
pub struct Credentials { pub username: String, pub password: String }

#[derive(Debug)]
pub struct AuthState {
    credentials: RwLock<Credentials>,
    tokens: DashMap<String, Option<Instant>>, // token -> expiry (None = never expires)
    token_lifetime: Option<Duration>,
    require_auth: bool,
    tcp_require_auth: bool,
    config_path: PathBuf, // Path to configuration file for persistence
}

fn random_string(len: usize) -> String {
    rand::rng().sample_iter(&Alphanumeric).take(len).map(char::from).collect()
}

impl AuthState {
    fn new(creds: Credentials, config: &TagCacheConfig, config_path: PathBuf) -> Self {
        let lifetime = config.authentication.token_lifetime_seconds;
        Self {
            credentials: RwLock::new(creds),
            tokens: DashMap::new(),
            token_lifetime: (lifetime > 0).then(|| Duration::from_secs(lifetime)),
            require_auth: config.security.require_auth,
            tcp_require_auth: config.security.tcp_require_auth,
            config_path,
        }
    }

    fn issue_token(&self) -> String {
        let token = random_string(48);
        self.tokens.insert(token.clone(), self.token_lifetime.map(|l| Instant::now() + l));
        token
    }

    fn validate_basic(&self, u: &str, p: &str) -> bool { let c = self.credentials.read(); ct_eq(&c.username, u) & ct_eq(&c.password, p) }

    fn validate_token(&self, t: &str) -> bool {
        self.tokens.get(t).is_some_and(|expiry| expiry.map_or(true, |at| Instant::now() < at))
    }

    // Drop expired tokens (called by the background sweeper) so logins cannot leak memory.
    fn purge_expired_tokens(&self) {
        let now = Instant::now();
        self.tokens.retain(|_, expiry| expiry.map_or(true, |at| now < at));
    }

    // Install new credentials, persist them and force every client to log in again.
    fn set_credentials(&self, new: Credentials) {
        *self.credentials.write() = new.clone();
        if let Err(e) = self.persist_credentials_to_config(new) {
            // Don't fail the operation, just warn: the change still applies until restart
            eprintln!("Warning: Failed to persist credentials to config file: {}", e);
        }
        self.tokens.clear();
    }

    fn rotate(&self) -> Credentials {
        let new = Credentials { username: random_string(16), password: random_string(24) };
        self.set_credentials(new.clone());
        new
    }

    fn change_password(&self, new_password: String) {
        let username = self.credentials.read().username.clone();
        self.set_credentials(Credentials { username, password: new_password });
    }

    fn reset_to_defaults(&self) {
        let defaults = AuthConfig::default();
        self.set_credentials(Credentials { username: defaults.username, password: defaults.password });
    }

    fn persist_credentials_to_config(&self, creds: Credentials) -> anyhow::Result<()> {
        // read_file (not load_from_file): environment overrides must not leak into the file
        let mut config = TagCacheConfig::read_file(&self.config_path)?;
        config.update_auth(Some(creds.username), Some(creds.password), &self.config_path)
    }
}

#[derive(Clone)]
pub struct AppState {
    pub cache: Arc<Cache>,
    pub auth: Arc<AuthState>,
    pub system: Arc<parking_lot::Mutex<System>>, // System monitor for CPU stats
    pub cluster: Option<Arc<Cluster>>,           // None = single server
}

// Request guard for auth (per-route, simpler + fast)
pub struct Authenticated;
impl FromRequestParts<Arc<AppState>> for Authenticated {
    type Rejection = (StatusCode, ResponseJson<serde_json::Value>);
    async fn from_request_parts(parts: &mut Parts, state: &Arc<AppState>) -> Result<Self, Self::Rejection> {
        // Requests from another node of the cluster were authenticated by the node the client talked to
        if state.cluster.as_ref().is_some_and(|c| c.is_internal(&parts.headers)) || is_authorized(&parts.headers, &state.auth) { return Ok(Authenticated); }
        Err(unauthorized())
    }
}

fn unauthorized() -> (StatusCode, ResponseJson<serde_json::Value>) {
    (StatusCode::UNAUTHORIZED, ResponseJson(serde_json::json!({"error":"unauthorized"})))
}

// Bearer token or Basic credentials in the Authorization header.
fn is_authorized(headers: &axum::http::HeaderMap, auth: &AuthState) -> bool {
    if !auth.require_auth { return true; }
    let Some(value) = headers.get(axum::http::header::AUTHORIZATION).and_then(|v| v.to_str().ok()) else { return false };
    if let Some(bearer) = value.strip_prefix("Bearer ") { return auth.validate_token(bearer); }
    value.strip_prefix("Basic ")
        .and_then(|basic| B64.decode(basic).ok())
        .and_then(|decoded| String::from_utf8(decoded).ok())
        .is_some_and(|pair| pair.split_once(':').is_some_and(|(u, p)| auth.validate_basic(u, p)))
}

// Compares secrets without stopping at the first different byte, so response time does not reveal a prefix match.
fn ct_eq(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |diff, (x, y)| diff | (x ^ y)) == 0
}

#[derive(Deserialize)] struct LoginBody { username:String, password:String }
#[derive(Serialize)] struct RotateResponse { ok:bool, username:String, password:String }

impl Cache {
    // Create a new cache with N shards and the default limits.
    pub fn new(num_shards: usize) -> Self {
        Self::with_config(num_shards, CacheConfig::default())
    }

    // Create a new cache with N shards and the limits / default TTL from the [cache] section.
    pub fn with_config(num_shards: usize, limits: CacheConfig) -> Self {
        assert!(num_shards > 0, "num_shards must be > 0");
        let (max_memory, policy) = ((limits.max_memory_mb as usize).saturating_mul(1 << 20), EvictionPolicy::parse(&limits.eviction_policy).unwrap_or(EvictionPolicy::AllKeysLru));
        let cache = Self {
            shards: (0..num_shards).map(|_| Shard::new()).collect(),
            hits: StripedCounter::default(),
            misses: StripedCounter::default(),
            max_memory: AtomicUsize::new(0), policy: AtomicU8::new(0), tracking: AtomicU8::new(0), evictions: AtomicU64::new(0),
            cluster: std::sync::OnceLock::new(),
            hasher: RandomState::new(), // Random seed hashing state for consistent distribution
            default_ttl: (limits.default_ttl_seconds > 0).then(|| Duration::from_secs(limits.default_ttl_seconds)),
            limits,
        };
        cache.set_eviction(max_memory, policy);
        cache
    }

    // Stored data counted against the limit: value bytes plus a flat estimate per key.
    pub fn used_memory(&self) -> usize {
        self.shards.iter().map(|s| s.bytes.load(Relaxed) + s.count.load(Relaxed) * ENTRY_OVERHEAD).sum()
    }
    pub fn eviction(&self) -> (usize, EvictionPolicy) { (self.max_memory.load(Relaxed), EvictionPolicy::from_u8(self.policy.load(Relaxed))) }
    pub fn evictions(&self) -> u64 { self.evictions.load(Relaxed) }

    // Change the memory limit (bytes, 0 = none) and policy on a running cache.
    pub fn set_eviction(&self, max_memory: usize, policy: EvictionPolicy) {
        self.max_memory.store(max_memory, Relaxed);
        self.policy.store(policy as u8, Relaxed);
        let on = max_memory > 0 && policy != EvictionPolicy::NoEviction;
        self.tracking.store(match policy {
            _ if !on => 0,
            EvictionPolicy::AllKeysLru | EvictionPolicy::VolatileLru => 1,
            EvictionPolicy::AllKeysLfu | EvictionPolicy::VolatileLfu => 2,
            _ => 0,
        }, Relaxed);
        for shard in &self.shards {
            if on && !shard.pooled.swap(true, Relaxed) {
                // Switching on: everything already stored becomes a candidate
                let keys: Vec<Key> = shard.entries.iter().map(|e| e.key().clone()).collect();
                shard.pool.lock().extend(keys);
            } else if !on && shard.pooled.swap(false, Relaxed) {
                *shard.pool.lock() = Vec::new();
            }
        }
    }

    // Called before every write: make sure there is room, evicting if the policy allows it.
    fn make_room(&self, key: &str) -> Result<(), &'static str> {
        let max = self.max_memory.load(Relaxed);
        if max == 0 || self.used_memory() <= max { return Ok(()); }
        let policy = EvictionPolicy::from_u8(self.policy.load(Relaxed));
        if policy == EvictionPolicy::NoEviction { return Err("out_of_memory"); }
        let start = (self.hasher.hash_one(key) as usize) % self.shards.len();
        // Bounded work per write; if the limit was lowered a lot, the following writes keep evicting
        for _ in 0..64 {
            if !self.evict_one(start, policy) { return Err("out_of_memory"); }
            if self.used_memory() <= max { break; }
        }
        Ok(())
    }

    // Remove one key chosen by `policy`, starting in shard `start`. False if nothing can be evicted.
    // ponytail: volatile-* policies sample all keys and skip those without a TTL, so they can miss
    // when under ~1% of keys have one; keep a second pool of TTL keys if that case matters.
    fn evict_one(&self, start: usize, policy: EvictionPolicy) -> bool {
        let now = now_ms();
        let any = matches!(policy, EvictionPolicy::AllKeysRandom | EvictionPolicy::VolatileRandom);
        for offset in 0..self.shards.len() {
            let shard = &self.shards[(start + offset) % self.shards.len()];
            let mut best: Option<(u64, Key)> = None;
            let (mut sampled, mut tries) = (0, 0);
            while sampled < EVICTION_SAMPLES && tries < 24 {
                tries += 1;
                // Copy one random key out; never hold the pool lock while touching the map
                let (index, key) = {
                    let pool = shard.pool.lock();
                    if pool.is_empty() { break; }
                    let index = rand::rng().random_range(0..pool.len());
                    (index, pool[index].clone())
                };
                // Expired keys score 0: they are the best thing to remove under any policy
                match shard.entries.get(key.as_str()).map(|e| if e.is_expired() { Some(0) } else { e.eviction_score(policy, now) }) {
                    None => { // deleted since it was pooled: drop the stale pool entry
                        let mut pool = shard.pool.lock();
                        if pool.get(index) == Some(&key) { pool.swap_remove(index); }
                    }
                    Some(None) => {} // not evictable under this policy
                    Some(Some(score)) => {
                        sampled += 1;
                        if best.as_ref().is_none_or(|(lowest, _)| score < *lowest) { best = Some((score, key)); }
                        if any { break; }
                    }
                }
            }
            if let Some((_, key)) = best {
                if shard.remove_where(key, |_| true).is_some() {
                    self.evictions.fetch_add(1, Relaxed);
                    return true;
                }
            }
        }
        false
    }

    // Decide which shard a key belongs to using hashing.
    fn shard_for(&self, key: &str) -> &Shard {
        &self.shards[(self.hasher.hash_one(key) as usize) % self.shards.len()]
    }

    // Enforce the [cache] limits. Errors are short machine-readable codes shared by HTTP and TCP.
    fn check_limits(&self, key: &str, value_len: usize, tags: &[Tag]) -> Result<(), &'static str> {
        if key.is_empty() { return Err("empty_key"); } // unreachable through /keys/{key} and unusable over the text protocols
        if key.len() > self.limits.max_key_length { return Err("key_too_long"); }
        if value_len > self.limits.max_value_length { return Err("value_too_large"); }
        if tags.len() > self.limits.max_tags_per_entry { return Err("too_many_tags"); }
        if tags.iter().any(|t| t.as_str().len() > self.limits.max_key_length) { return Err("tag_too_long"); }
        Ok(())
    }

    // Longest TCP protocol line a valid command can need (bounds per-connection memory).
    fn max_line_len(&self) -> usize {
        self.limits.max_value_length
            .saturating_add(self.limits.max_key_length.saturating_mul(self.limits.max_tags_per_entry.saturating_add(1)))
            .saturating_add(64)
    }

    // Insert or update a key with value + tags + optional TTL.
    pub fn put(&self, key: Key, value: String, tags: Vec<Tag>, ttl: Option<Duration>) -> Result<(), &'static str> {
        self.set_when(key, value, tags, ttl, None).map(|_| ())
    }

    // Conditional write. `must_exist`: None = always, Some(false) = only if absent (ADD / SET NX),
    // Some(true) = only if present (SET XX). An expired entry counts as absent.
    // The slot lock is held from the check to the write, so the whole thing is atomic.
    pub fn set_when(&self, key: Key, value: String, tags: Vec<Tag>, ttl: Option<Duration>, must_exist: Option<bool>) -> Result<bool, &'static str> {
        self.check_limits(key.as_str(), value.len(), &tags)?;
        self.make_room(key.as_str())?;
        let shard = self.shard_for(key.as_str());
        let slot = shard.entries.entry(key);
        let exists = matches!(&slot, MapEntry::Occupied(o) if !o.get().is_expired());
        if must_exist.is_some_and(|wanted| wanted != exists) { return Ok(false); }
        shard.store(slot, Entry::new(value, tags, ttl.or(self.default_ttl)));
        Ok(true)
    }

    // Atomically add a key only if it doesn't exist. Returns true if added, false if key already exists.
    // This provides atomic protection against race conditions and prevents accidental overwrites.
    pub fn add(&self, key: Key, value: String, tags: Vec<Tag>, ttl: Option<Duration>) -> Result<bool, &'static str> {
        self.set_when(key, value, tags, ttl, Some(false))
    }

    // Atomically increment a numeric value stored at key. Creates key with increment if it doesn't exist.
    // Returns Ok(new_value) on success, Err(reason) if value is not numeric or other error.
    // Similar to Redis INCR/INCRBY, except that every increment restarts the entry's TTL clock.
    pub fn increment(&self, key: Key, by: i64, tags: Vec<Tag>, ttl: Option<Duration>) -> Result<i64, String> {
        self.increment_with(key, by, tags, ttl, true)
    }

    // `restart_ttl = false` gives exact Redis semantics: the remaining TTL is left untouched.
    fn increment_with(&self, key: Key, by: i64, tags: Vec<Tag>, ttl: Option<Duration>, restart_ttl: bool) -> Result<i64, String> {
        self.check_limits(key.as_str(), 0, &tags)?;
        self.make_room(key.as_str())?;
        let shard = self.shard_for(key.as_str());
        let mut slot = shard.entries.entry(key);
        if let MapEntry::Occupied(o) = &mut slot {
            if !o.get().is_expired() {
                let current = o.get().value.trim().parse::<i64>().map_err(|_| "value is not an integer")?;
                let new_value = current.checked_add(by).ok_or("integer overflow")?;
                let new_text = new_value.to_string();
                if !tags.is_empty() { shard.reindex(o.key(), &o.get().tags, &tags); }
                let before = Shard::weight(o.key(), o.get());
                let entry = o.get_mut();
                entry.value = new_text;
                if restart_ttl {
                    entry.created_at = Instant::now();
                    entry.created_system = SystemTime::now();
                }
                if ttl.is_some() { entry.ttl = ttl; }                                // Update TTL if provided
                if !tags.is_empty() { entry.tags = SmallVec::from_vec(tags); }       // Replace tags if provided
                shard.bytes.fetch_add(Shard::weight(o.key(), o.get()), Relaxed);
                shard.bytes.fetch_sub(before, Relaxed);
                shard.puts.fetch_add(1, Relaxed);
                return Ok(new_value);
            }
        }
        // Missing or expired: start from zero (still under the slot lock, so this is atomic too)
        shard.store(slot, Entry::new(by.to_string(), tags, ttl.or(self.default_ttl)));
        Ok(by)
    }

    // Atomically decrement a numeric value stored at key. Creates key with -decrement if it doesn't exist.
    pub fn decrement(&self, key: Key, by: i64, tags: Vec<Tag>, ttl: Option<Duration>) -> Result<i64, String> {
        // Decrement is just increment with negative value
        self.increment(key, by.checked_neg().ok_or("integer overflow")?, tags, ttl)
    }

    // Run `f` on the value if present and not expired (counts a hit or a miss).
    // The value is borrowed straight from the map: no copy unless `f` makes one.
    pub fn get_with<R>(&self, key: &str, f: impl FnOnce(&str) -> R) -> Option<R> {
        let shard = self.shard_for(key);
        match shard.entries.get(key) {
            Some(entry) if !entry.is_expired() => {
                self.hits.incr();
                let tracking = self.tracking.load(Relaxed);
                if tracking != 0 { entry.touch.record(tracking == 2); }
                return Some(f(&entry.value));
            }
            Some(_) => {} // Expired: fall through and remove it once the read guard is gone
            None => {
                self.misses.incr();
                return None;
            }
        }
        shard.remove_where(Key::new(key), Entry::is_expired);
        self.misses.incr();
        None
    }

    // Retrieve a value if present and not expired.
    pub fn get(&self, key: &Key) -> Option<String> {
        self.get_with(key.as_str(), str::to_owned)
    }

    // Look at a live entry (value + metadata) without touching the hit/miss counters.
    pub fn peek<R>(&self, key: &str, f: impl FnOnce(&Entry) -> R) -> Option<R> {
        let entry = self.shard_for(key).entries.get(key)?;
        (!entry.is_expired()).then(|| f(&entry))
    }

    // Run `f` on a live entry while holding its slot lock (None if missing or expired).
    fn with_live_slot<R>(&self, key: &str, f: impl FnOnce(&Shard, &mut dashmap::mapref::entry::OccupiedEntry<'_, Key, Entry>) -> R) -> Option<R> {
        let shard = self.shard_for(key);
        match shard.entries.entry(Key::new(key)) {
            MapEntry::Occupied(mut slot) if !slot.get().is_expired() => Some(f(shard, &mut slot)),
            _ => None,
        }
    }

    // Set (Some) or clear (None) the time-to-live of an existing key, counted from now.
    pub fn expire(&self, key: &str, ttl: Option<Duration>) -> bool {
        self.with_live_slot(key, |_, slot| {
            let entry = slot.get_mut();
            entry.created_at = Instant::now();
            entry.ttl = ttl;
        }).is_some()
    }

    // Replace the tags of an existing key. Ok(false) if the key does not exist.
    pub fn set_tags(&self, key: &str, tags: Vec<Tag>) -> Result<bool, &'static str> {
        self.check_limits(key, 0, &tags)?;
        self.make_room(key)?; // new tags take memory too
        Ok(self.with_live_slot(key, |shard, slot| {
            shard.reindex(slot.key(), &slot.get().tags, &tags);
            let before = Shard::weight(slot.key(), slot.get());
            slot.get_mut().tags = SmallVec::from_vec(tags);
            shard.bytes.fetch_add(Shard::weight(slot.key(), slot.get()), Relaxed);
            shard.bytes.fetch_sub(before, Relaxed);
        }).is_some())
    }

    // Atomically remove a key and return its value (Redis GETDEL).
    pub fn take(&self, key: &str) -> Option<String> {
        let shard = self.shard_for(key);
        let entry = shard.remove_where(Key::new(key), |e| !e.is_expired())?;
        shard.invalidations.fetch_add(1, Relaxed);
        Some(entry.value)
    }

    // Number of stored entries (may include expired ones the sweeper has not reached yet).
    pub fn len(&self) -> usize {
        self.shards.iter().map(|s| s.entries.len()).sum()
    }

    // Visit every live entry. `f` runs under a map read lock: it must not call back into the cache.
    pub fn for_each_live(&self, mut f: impl FnMut(&Key, &Entry)) {
        for shard in &self.shards {
            for entry in shard.entries.iter() {
                if !entry.is_expired() { f(entry.key(), entry.value()); }
            }
        }
    }

    // Return all keys that have a given tag (filtering expired ones).
    pub fn get_keys_by_tag(&self, tag: &Tag) -> Vec<Key> {
        let mut result = Vec::new();
        for shard in &self.shards {                     // Scan every shard (O(shards + keys_for_tag))
            result.extend(shard.keys_for(tag).into_iter()
                .filter(|key| shard.entries.get(key).is_some_and(|e| !e.is_expired())));
        }
        result
    }

    // Invalidate (remove) a single key (and detach all its tags).
    pub fn invalidate_key(&self, key: &Key) -> bool {
        let shard = self.shard_for(key.as_str());
        let removed = shard.remove_where(key.clone(), |_| true).is_some();
        if removed { shard.invalidations.fetch_add(1, Relaxed); }
        removed
    }

    // Remove the entries indexed under `tag` that satisfy `pred`; returns number removed.
    // `pred` is re-checked under the slot lock, so a key that was concurrently rewritten
    // without the tag is left alone.
    fn invalidate_matching(&self, tag: &Tag, pred: impl Fn(&Entry) -> bool) -> usize {
        let mut count = 0;
        for shard in &self.shards {
            let removed = shard.keys_for(tag).into_iter().filter(|key| shard.remove_where(key.clone(), &pred).is_some()).count();
            shard.invalidations.fetch_add(removed as u64, Relaxed);
            count += removed;
        }
        count
    }

    // Invalidate all keys for a tag; returns number of removed entries.
    pub fn invalidate_tag(&self, tag: &Tag) -> usize {
        self.invalidate_matching(tag, |entry| entry.tags.contains(tag))
    }

    // Invalidate keys carrying ANY of the tags.
    pub fn invalidate_tags_any(&self, tags: &[Tag]) -> usize {
        tags.iter().map(|tag| self.invalidate_tag(tag)).sum()
    }

    // Invalidate keys carrying ALL of the tags.
    pub fn invalidate_tags_all(&self, tags: &[Tag]) -> usize {
        let Some(first) = tags.first() else { return 0 };
        self.invalidate_matching(first, |entry| tags.iter().all(|t| entry.tags.contains(t)))
    }

    // Sweep pass: remove all expired entries (lazy removal also happens on get()).
    pub fn cleanup_expired(&self) -> usize {
        let mut count = 0;
        for shard in &self.shards {
            // Collect first: removing while iterating would deadlock on the map's own locks
            let expired: Vec<Key> = shard.entries.iter().filter(|e| e.is_expired()).map(|e| e.key().clone()).collect();
            count += expired.into_iter().filter(|key| shard.remove_where(key.clone(), Entry::is_expired).is_some()).count();
        }
        count
    }

    // Snapshot statistics (sums the per-shard counters).
    pub fn get_stats(&self) -> CacheStats {
        let sum = |counter: fn(&Shard) -> &AtomicU64| self.shards.iter().map(|s| counter(s).load(Relaxed)).sum();
        CacheStats {
            hits: self.hits.sum(),
            misses: self.misses.sum(),
            puts: sum(|s| &s.puts),
            invalidations: sum(|s| &s.invalidations),
        }
    }

    pub fn flush_all(&self) -> usize { // Remove ALL entries and tag indexes; return number removed
        let mut total = 0;
        for shard in &self.shards {
            let mut removed = 0;
            // retain() holds each slot lock while we unlink the entry, so a concurrent put
            // cannot end up stored without its tag index
            shard.entries.retain(|key, entry| {
                shard.reindex(key, &entry.tags, &[]);
                shard.bytes.fetch_sub(Shard::weight(key, entry), Relaxed);
                shard.count.fetch_sub(1, Relaxed);
                removed += 1;
                false
            });
            shard.pool.lock().clear();
            shard.invalidations.fetch_add(removed as u64, Relaxed);
            total += removed;
        }
        total
    }
}

// =============================
// HTTP REQUEST / RESPONSE TYPES
// =============================
// Structures below represent shapes of JSON payloads. serde derives (Deserialize/Serialize) generate code.
#[derive(Deserialize)]
pub struct PutRequest { // Input for /put and /add
    pub key: String,
    pub value: String,
    #[serde(default)]
    pub tags: Vec<String>,
    pub ttl_seconds: Option<u64>, // Alternative TTL unit
    pub ttl_ms: Option<u64>,      // Preferred millisecond TTL
}

#[derive(Deserialize)]
pub struct IncrementRequest { // Input for /incr and /decr
    pub key: String,
    pub by: Option<i64>,          // Amount to increment/decrement by (default: 1)
    pub tags: Option<Vec<String>>, // Optional tags to set/update
    pub ttl_seconds: Option<u64>, // Alternative TTL unit
    pub ttl_ms: Option<u64>,      // Preferred millisecond TTL
}

#[derive(Serialize)]
pub struct PutResponse { // Output of /put
    pub ok: bool,
    pub ttl_ms: Option<u64>,
}

#[derive(Serialize)]
pub struct AddResponse { // Output of /add
    pub ok: bool,
    pub added: bool,      // true if key was added, false if key already existed
    pub ttl_ms: Option<u64>,
}

#[derive(Deserialize)]
pub struct KeysByTagQuery { // Query parameters (?tag=...&limit=...)
    pub tag: String,
    pub limit: Option<usize>,
}

#[derive(Serialize)]
pub struct KeysByTagResponse { // Response for keys-by-tag
    pub keys: Vec<String>,
}

#[derive(Deserialize)]
pub struct InvalidateKeyRequest { // Body for /invalidate-key
    pub key: String,
}

#[derive(Deserialize)]
pub struct InvalidateTagRequest { // Body for /invalidate-tag
    pub tag: String,
}

#[derive(Serialize)]
pub struct InvalidateResponse { // Shared invalidation response
    pub success: bool,
    pub count: Option<usize>, // Present for tag invalidation
}

#[derive(Serialize, Clone)]
pub struct StatsResponse { // /stats output (extended)
    pub hits: u64,
    pub misses: u64,
    pub puts: u64,
    pub invalidations: u64,
    pub hit_ratio: f64,
    pub items: usize,
    pub bytes: usize,
    pub tags: usize,
    pub evictions: u64,          // keys removed to stay under the memory limit
    pub used_memory: usize,      // bytes counted against the limit
    pub max_memory: usize,       // the limit in bytes; 0 = none
    pub eviction_policy: &'static str,
    pub shard_count: usize,
    pub shard_items: Vec<usize>,   // length = shard_count
    pub shard_bytes: Vec<usize>,   // length = shard_count
}

// RESTful key endpoints types
#[derive(Deserialize)]
pub struct KeyUpsertBody {
    pub value: serde_json::Value,
    pub ttl_ms: Option<u64>,
    pub tags: Option<Vec<String>>,
}

#[derive(Deserialize, Default)]
pub struct SearchBody {
    pub q: Option<String>,
    pub pattern: Option<String>, // glob over keys: * ? and \ escapes
    pub tag_any: Option<Vec<String>>,
    pub tag_all: Option<Vec<String>>,
    pub limit: Option<usize>,
}

#[derive(Serialize)]
pub struct SearchResultItem { pub key: String, pub ttl_ms: Option<u64>, pub tags: Vec<String>, pub created_ms: Option<u64> }
#[derive(Serialize)]
pub struct SearchResult { pub keys: Vec<SearchResultItem> }

impl SearchResultItem {
    fn new(key: &str, entry: &Entry) -> Self {
        Self { key: key.to_string(), ttl_ms: entry.remaining_ttl_ms(), tags: entry.tag_names(), created_ms: entry.created_ms() }
    }
}

#[derive(Deserialize)]
pub struct InvalidateTagsBody { pub tags: Vec<String>, pub mode: Option<String> }
#[derive(Deserialize)]
pub struct InvalidateKeysBody { pub keys: Vec<String> }

#[derive(Deserialize)]
pub struct BulkKeysBody { pub keys: Vec<String>, #[serde(default)] pub raw: bool }

// ?raw=true on GET /keys/:key (and "raw": true on bulk get): return the value exactly as stored,
// as a string, instead of parsing it as JSON. Client libraries use this so "42" stays "42".
#[derive(Deserialize)]
pub struct RawQuery { #[serde(default)] pub raw: bool }

// Rejections for requests that break the [cache] limits: HTTP 400 + {"ok":false,"error":"<code>"}
type ApiError = (StatusCode, ResponseJson<serde_json::Value>);
fn bad_request(code: &str) -> ApiError {
    (StatusCode::BAD_REQUEST, ResponseJson(serde_json::json!({"ok": false, "error": code})))
}

fn to_tags(tags: Vec<String>) -> Vec<Tag> { tags.into_iter().map(Tag::new).collect() }

// Stored values are strings; the REST endpoints hand JSON back as JSON when it parses.
fn value_as_json(raw: &str) -> serde_json::Value {
    serde_json::from_str(raw).unwrap_or_else(|_| serde_json::Value::String(raw.to_string()))
}

fn entry_json(key: &str, entry: &Entry, raw: bool) -> serde_json::Value {
    let value = if raw { serde_json::Value::String(entry.value.clone()) } else { value_as_json(&entry.value) };
    serde_json::json!({"key": key, "value": value, "ttl_ms": entry.remaining_ttl_ms(), "tags": entry.tag_names(), "created_ms": entry.created_ms()})
}

// =============================
// HTTP HANDLERS
// Each handler is async and receives shared state via Axum's State extractor.
// =============================
async fn put_handler(State(state): State<Arc<AppState>>, _auth: Authenticated, Json(req): Json<PutRequest>) -> Result<ResponseJson<PutResponse>, ApiError> {
    let ttl = req.ttl_ms.map(Duration::from_millis).or_else(|| req.ttl_seconds.map(Duration::from_secs));
    state.cache.put(Key::new(req.key), req.value, to_tags(req.tags), ttl).map_err(bad_request)?;
    Ok(ResponseJson(PutResponse { ok: true, ttl_ms: ttl.map(|d| d.as_millis() as u64) }))
}

// ADD handler - atomically adds key only if it doesn't exist
async fn add_handler(State(state): State<Arc<AppState>>, _auth: Authenticated, Json(req): Json<PutRequest>) -> Result<ResponseJson<AddResponse>, ApiError> {
    let ttl = req.ttl_ms.map(Duration::from_millis).or_else(|| req.ttl_seconds.map(Duration::from_secs));
    let added = state.cache.add(Key::new(req.key), req.value, to_tags(req.tags), ttl).map_err(bad_request)?;
    Ok(ResponseJson(AddResponse { ok: true, added, ttl_ms: ttl.map(|d| d.as_millis() as u64) }))
}

// Shared body of /incr and /decr: 200 with {"ok":false,"error":...} when the value is not a number
fn counter_response(state: &AppState, req: IncrementRequest, decrement: bool) -> ResponseJson<serde_json::Value> {
    let by = req.by.unwrap_or(1); // Default step is 1
    let tags = to_tags(req.tags.unwrap_or_default());
    let ttl = req.ttl_ms.map(Duration::from_millis).or_else(|| req.ttl_seconds.map(Duration::from_secs));
    let key = Key::new(req.key);
    let result = if decrement { state.cache.decrement(key, by, tags, ttl) } else { state.cache.increment(key, by, tags, ttl) };
    ResponseJson(match result {
        Ok(new_value) => serde_json::json!({"ok": true, "value": new_value, "ttl_ms": ttl.map(|d| d.as_millis() as u64)}),
        Err(error) => serde_json::json!({"ok": false, "error": error}),
    })
}

// INCREMENT handler - atomically increment a numeric value
async fn increment_handler(State(state): State<Arc<AppState>>, _auth: Authenticated, Json(req): Json<IncrementRequest>) -> ResponseJson<serde_json::Value> {
    counter_response(&state, req, false)
}

// DECREMENT handler - atomically decrement a numeric value
async fn decrement_handler(State(state): State<Arc<AppState>>, _auth: Authenticated, Json(req): Json<IncrementRequest>) -> ResponseJson<serde_json::Value> {
    counter_response(&state, req, true)
}

// GET handler returns either {value: ...} or {error: "not_found"}
async fn get_handler(State(state): State<Arc<AppState>>, _auth: Authenticated, Path(key): Path<String>) -> ResponseJson<serde_json::Value> {
    ResponseJson(state.cache.get_with(&key, |value| serde_json::json!({"value": value})).unwrap_or_else(|| serde_json::json!({"error": "not_found"})))
}

// List keys associated with a tag.
async fn keys_by_tag_handler(State(state): State<Arc<AppState>>, _auth: Authenticated, Query(query): Query<KeysByTagQuery>) -> ResponseJson<KeysByTagResponse> {
    let keys = state.cache.get_keys_by_tag(&Tag::new(query.tag));
    let limit = query.limit.unwrap_or(usize::MAX);
    ResponseJson(KeysByTagResponse { keys: keys.iter().take(limit).map(|k| k.as_str().to_string()).collect() })
}

// Invalidate single key.
async fn invalidate_key_handler(State(state): State<Arc<AppState>>, _auth: Authenticated, Json(req): Json<InvalidateKeyRequest>) -> ResponseJson<InvalidateResponse> {
    let success = state.cache.invalidate_key(&Key::new(req.key));
    ResponseJson(InvalidateResponse { success, count: None })
}

// Invalidate all keys with a tag.
async fn invalidate_tag_handler(State(state): State<Arc<AppState>>, _auth: Authenticated, Json(req): Json<InvalidateTagRequest>) -> ResponseJson<InvalidateResponse> {
    let count = state.cache.invalidate_tag(&Tag::new(req.tag));
    ResponseJson(InvalidateResponse { success: count > 0, count: Some(count) })
}

// Flush all keys
async fn flush_handler(State(state): State<Arc<AppState>>, _auth: Authenticated) -> ResponseJson<InvalidateResponse> { let count = state.cache.flush_all(); ResponseJson(InvalidateResponse { success: true, count: Some(count) }) }

// Return stats snapshot. Cost is O(shards + distinct tags): item and byte totals come from counters.
async fn stats_handler(State(state): State<Arc<AppState>>, _auth: Authenticated) -> ResponseJson<StatsResponse> {
    let stats = state.cache.get_stats();
    let hit_ratio = if stats.hits + stats.misses > 0 {            // Avoid divide by zero
        stats.hits as f64 / (stats.hits + stats.misses) as f64
    } else { 0.0 };
    let shards = &state.cache.shards;
    let shard_items: Vec<usize> = shards.iter().map(|s| s.entries.len()).collect();
    let shard_bytes: Vec<usize> = shards.iter().map(|s| s.bytes.load(Relaxed)).collect();
    // A tag used by keys in several shards is indexed once per shard: count distinct names
    let mut tag_set: HashSet<Tag, RandomState> = HashSet::default();
    for shard in shards { tag_set.extend(shard.tag_to_keys.iter().map(|t| t.key().clone())); }
    ResponseJson(StatsResponse {                                   // Build JSON struct
        hits: stats.hits,
        misses: stats.misses,
        puts: stats.puts,
        invalidations: stats.invalidations,
        hit_ratio,
        items: shard_items.iter().sum(),
        bytes: shard_bytes.iter().sum(),
        tags: tag_set.len(),
        evictions: state.cache.evictions(),
        used_memory: state.cache.used_memory(),
        max_memory: state.cache.eviction().0,
        eviction_policy: state.cache.eviction().1.name(),
        shard_count: shards.len(),
        shard_items,
        shard_bytes,
    })
}

// =============================
// REST: GET /keys/:key -> metadata
// =============================
async fn rest_get_key(State(state): State<Arc<AppState>>, _auth: Authenticated, Path(key): Path<String>, Query(query): Query<RawQuery>) -> ResponseJson<serde_json::Value> {
    ResponseJson(state.cache.peek(&key, |entry| entry_json(&key, entry, query.raw)).unwrap_or_else(|| serde_json::json!({"error":"not_found"})))
}

// PUT /keys/:key
async fn rest_put_key(State(state): State<Arc<AppState>>, _auth: Authenticated, Path(key): Path<String>, Json(body): Json<KeyUpsertBody>) -> Result<ResponseJson<serde_json::Value>, ApiError> {
    let ttl = body.ttl_ms.map(Duration::from_millis);
    // store string representation
    let value_str = match body.value { serde_json::Value::String(s) => s, other => other.to_string() };
    state.cache.put(Key::new(key), value_str, to_tags(body.tags.unwrap_or_default()), ttl).map_err(bad_request)?;
    Ok(ResponseJson(serde_json::json!({"ok":true,"ttl_ms": ttl.map(|d| d.as_millis() as u64)})))
}

// DELETE /keys/:key
async fn rest_delete_key(State(state): State<Arc<AppState>>, _auth: Authenticated, Path(key): Path<String>) -> ResponseJson<serde_json::Value> {
    let removed = state.cache.invalidate_key(&Key::new(key));
    ResponseJson(serde_json::json!({"ok": removed, "deleted": if removed {1} else {0}}))
}

// POST /keys/bulk/get { keys: [] }
async fn bulk_get_handler(State(state): State<Arc<AppState>>, _auth: Authenticated, Json(body): Json<BulkKeysBody>) -> ResponseJson<serde_json::Value> {
    let items: Vec<serde_json::Value> = body.keys.iter().filter_map(|k| state.cache.peek(k, |entry| entry_json(k, entry, body.raw))).collect();
    ResponseJson(serde_json::json!({"items": items}))
}

// Shared by POST /keys/bulk/delete and POST /invalidate/keys { keys: [] }
async fn invalidate_keys_handler(State(state): State<Arc<AppState>>, _auth: Authenticated, Json(body): Json<BulkKeysBody>) -> ResponseJson<serde_json::Value> {
    let count = body.keys.iter().filter(|k| state.cache.invalidate_key(&Key::new(k))).count();
    ResponseJson(serde_json::json!({"success": true, "count": count}))
}

// POST /search — by tags (tag_all, else tag_any), else by key prefix `q`, else everything.
// Prefix and full listings scan the whole cache and return the newest entries first.
async fn search_handler(State(state): State<Arc<AppState>>, _auth: Authenticated, Json(body): Json<SearchBody>) -> ResponseJson<SearchResult> {
    let cache = &state.cache;
    let limit = body.limit.unwrap_or(100);
    let results: Vec<SearchResultItem> = if let Some(tags) = body.tag_all.filter(|v| !v.is_empty()) {
        // Keys of the first tag that also carry all the others
        let tags = to_tags(tags);
        cache.get_keys_by_tag(&tags[0]).iter()
            .filter_map(|k| cache.peek(k.as_str(), |e| tags.iter().all(|t| e.tags.contains(t)).then(|| SearchResultItem::new(k.as_str(), e))).flatten())
            .take(limit).collect()
    } else if let Some(tags) = body.tag_any.filter(|v| !v.is_empty()) {
        let mut seen = HashSet::new();
        tags.into_iter().flat_map(|t| cache.get_keys_by_tag(&Tag::new(t)))
            .filter(|k| seen.insert(k.clone()))
            .filter_map(|k| cache.peek(k.as_str(), |e| SearchResultItem::new(k.as_str(), e)))
            .take(limit).collect()
    } else {
        let prefix = body.q.unwrap_or_default();
        let pattern = body.pattern.unwrap_or_default();
        let mut found = Vec::new();
        cache.for_each_live(|key, entry| {
            let key = key.as_str();
            if key.starts_with(&prefix) && (pattern.is_empty() || glob_match(pattern.as_bytes(), key.as_bytes())) { found.push(SearchResultItem::new(key, entry)); }
        });
        found.sort_by(|a, b| b.created_ms.cmp(&a.created_ms));
        found.truncate(limit);
        found
    };
    ResponseJson(SearchResult { keys: results })
}

// POST /invalidate/tags { tags: [], mode: "any" | "all" }
async fn invalidate_tags_handler(State(state): State<Arc<AppState>>, _auth: Authenticated, Json(body): Json<InvalidateTagsBody>) -> Result<ResponseJson<serde_json::Value>, ApiError> {
    let tags = to_tags(body.tags);
    let count = match body.mode.as_deref().unwrap_or("any") {
        "any" => state.cache.invalidate_tags_any(&tags),
        "all" => state.cache.invalidate_tags_all(&tags),
        _ => return Err(bad_request("unknown_mode")), // a typo must not silently pick the other meaning
    };
    Ok(ResponseJson(serde_json::json!({"success": true, "count": count})))
}

// AUTH handlers
async fn login_handler(State(state): State<Arc<AppState>>, Json(body): Json<LoginBody>) -> (StatusCode, ResponseJson<serde_json::Value>) {
    if state.auth.validate_basic(&body.username, &body.password) {
        let token = state.auth.issue_token();
        // expires_in is the configured token lifetime in seconds (0 = never expires)
        return (StatusCode::OK, ResponseJson(serde_json::json!({"token": token, "expires_in": state.auth.token_lifetime.map_or(0, |l| l.as_secs()) })));
    }
    (StatusCode::UNAUTHORIZED, ResponseJson(serde_json::json!({"error":"invalid_credentials"})))
}

async fn rotate_handler(State(state): State<Arc<AppState>>, _authd: Authenticated) -> ResponseJson<RotateResponse> { let new = state.auth.rotate();
    ResponseJson(RotateResponse { ok: true, username: new.username, password: new.password }) }

async fn change_password_handler(State(state): State<Arc<AppState>>, _authd: Authenticated, Json(body): Json<serde_json::Value>) -> ResponseJson<serde_json::Value> {
    match body.get("new_password").and_then(|p| p.as_str()) {
        Some(new_password) if !new_password.is_empty() => {
            state.auth.change_password(new_password.to_string());
            ResponseJson(serde_json::json!({"success": true}))
        }
        _ => ResponseJson(serde_json::json!({"success": false, "error": "new_password is required"})),
    }
}

async fn reset_credentials_handler(State(state): State<Arc<AppState>>, _authd: Authenticated) -> ResponseJson<serde_json::Value> {
    state.auth.reset_to_defaults();
    ResponseJson(serde_json::json!({"success": true}))
}

// GET /config/eviction -> the memory limit, policy and how they are doing
fn eviction_json(cache: &Cache) -> ResponseJson<serde_json::Value> {
    let (max_memory, policy) = cache.eviction();
    ResponseJson(serde_json::json!({
        "max_memory_mb": max_memory >> 20, "policy": policy.name(), "policies": EvictionPolicy::names(),
        "used_bytes": cache.used_memory(), "evictions": cache.evictions(),
    }))
}
async fn get_eviction_handler(State(state): State<Arc<AppState>>, _auth: Authenticated) -> ResponseJson<serde_json::Value> { eviction_json(&state.cache) }

// PUT /config/eviction { max_memory_mb?, policy? } -> applies at once and is saved to the config file
async fn put_eviction_handler(State(state): State<Arc<AppState>>, _auth: Authenticated, Json(body): Json<serde_json::Value>) -> Result<ResponseJson<serde_json::Value>, ApiError> {
    let (current_max, current_policy) = state.cache.eviction();
    let policy = match body.get("policy") {
        Some(name) => name.as_str().and_then(EvictionPolicy::parse).ok_or_else(|| bad_request("unknown_policy"))?,
        None => current_policy,
    };
    let max_memory_mb = match body.get("max_memory_mb") {
        Some(mb) => mb.as_u64().filter(|mb| *mb <= 16 << 20).ok_or_else(|| bad_request("invalid_max_memory_mb"))?,
        None => (current_max >> 20) as u64,
    };
    state.cache.set_eviction((max_memory_mb as usize) << 20, policy);
    let path = &state.auth.config_path;
    let saved = TagCacheConfig::read_file(path).and_then(|mut config| {
        config.cache.max_memory_mb = max_memory_mb;
        config.cache.eviction_policy = policy.name().to_string();
        config.save_to_file(path)
    });
    if let Err(e) = saved { warn!("Eviction settings applied but not saved to {}: {}", path.display(), e); }
    Ok(eviction_json(&state.cache))
}

// =============================
// CLUSTER (sharding)
// Several servers share the keys so capacity grows with every node. There are no copies: when a
// node is down, its share of the cache is unavailable until it is back (empty), like any cache miss.
//
// - The 16384 Redis Cluster hash slots (CRC16 of the key) are split evenly over cluster.nodes, in
//   list order. Every node has the same list, so every node agrees on who owns a key.
// - A client may talk to any node. A request for a key owned elsewhere is forwarded to its owner.
//   Requests about tags, key lists, stats and flush are sent to every node and the answers merged.
// - Redis Cluster clients work unchanged: CLUSTER SLOTS/SHARDS/NODES describe the layout, so they
//   send each key straight to its owner and never need forwarding.
// - Membership is static. To add or remove a node, change the list everywhere and restart; keys
//   whose slots moved are simply misses afterwards.
//   ponytail: no live resharding or key migration; add slot migration if restarts become a problem.
// =============================
const CLUSTER_SLOTS: usize = 16384;
const CLUSTER_HEADER: &str = "x-tagcache-cluster";

pub struct Cluster {
    pub nodes: Vec<ClusterNode>,
    pub me: usize, // index of this server in `nodes`
    secret: String,
    max_body: usize,
    http: reqwest::Client,
}

// Hand-written so the secret never ends up in a log line.
impl std::fmt::Debug for Cluster {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Cluster").field("nodes", &self.nodes).field("me", &self.me).finish_non_exhaustive()
    }
}

// What a peer answered: HTTP status and body. Err = could not be reached.
type PeerReply = Result<(u16, Vec<u8>), String>;

impl Cluster {
    pub fn new(config: &ClusterConfig, max_body: usize) -> anyhow::Result<Option<Arc<Self>>> {
        let Some(me) = config.nodes.iter().position(|n| n.name == config.node) else { return Ok(None) };
        let http = reqwest::Client::builder().connect_timeout(Duration::from_secs(1)).timeout(Duration::from_secs(5)).build()?;
        Ok(Some(Arc::new(Self { nodes: config.nodes.clone(), me, secret: config.secret.clone(), max_body, http })))
    }

    // Redis Cluster key slot: CRC16/XMODEM of the key, or of the text inside the first non-empty {...}
    pub fn slot(key: &str) -> usize {
        let bytes = key.as_bytes();
        let hashed = match bytes.iter().position(|b| *b == b'{') {
            Some(open) => match bytes[open + 1..].iter().position(|b| *b == b'}') {
                Some(len) if len > 0 => &bytes[open + 1..open + 1 + len],
                _ => bytes,
            },
            None => bytes,
        };
        let mut crc: u16 = 0;
        for byte in hashed {
            crc ^= (*byte as u16) << 8;
            for _ in 0..8 { crc = if crc & 0x8000 != 0 { (crc << 1) ^ 0x1021 } else { crc << 1 }; }
        }
        crc as usize % CLUSTER_SLOTS
    }

    pub fn owner(&self, key: &str) -> usize { Self::slot(key) * self.nodes.len() / CLUSTER_SLOTS }

    // First and last slot of node `index` (the inverse of `owner`).
    pub fn slot_range(&self, index: usize) -> (usize, usize) {
        let first = |i: usize| (i * CLUSTER_SLOTS).div_ceil(self.nodes.len());
        (first(index), first(index + 1) - 1)
    }

    fn is_internal(&self, headers: &axum::http::HeaderMap) -> bool {
        headers.get(CLUSTER_HEADER).and_then(|v| v.to_str().ok()).is_some_and(|given| ct_eq(given, &self.secret))
    }

    // Stable 40-character id, the same on every node (Redis clients key their node tables on it).
    fn node_id(&self, index: usize) -> String {
        let name: String = self.nodes[index].name.bytes().map(|b| format!("{:02x}", b)).collect();
        format!("{:08x}{:0<32.32}", index, name)
    }

    async fn send(&self, index: usize, method: reqwest::Method, path: &str, body: Vec<u8>) -> PeerReply {
        let node = &self.nodes[index];
        let response = self.http.request(method, format!("http://{}:{}{}", node.host, node.http_port, path))
            .header(CLUSTER_HEADER, &self.secret)
            .header(header::CONTENT_TYPE, "application/json")
            .body(body).send().await.map_err(|e| e.to_string())?;
        let status = response.status().as_u16();
        Ok((status, response.bytes().await.map_err(|e| e.to_string())?.to_vec()))
    }

    // The same request to every other node, at once. One reply per peer, with its index.
    async fn ask_peers(self: &Arc<Self>, method: reqwest::Method, path: &str, body: &[u8]) -> Vec<(usize, PeerReply)> {
        let mut tasks = tokio::task::JoinSet::new();
        for index in (0..self.nodes.len()).filter(|i| *i != self.me) {
            let (cluster, method, path, body) = (self.clone(), method.clone(), path.to_string(), body.to_vec());
            tasks.spawn(async move { (index, cluster.send(index, method, &path, body).await) });
        }
        let mut replies = Vec::with_capacity(self.nodes.len());
        while let Some(joined) = tasks.join_next().await {
            if let Ok(reply) = joined { replies.push(reply); }
        }
        for (index, reply) in &replies {
            if let Err(error) = reply { warn!("Cluster node '{}' did not answer {}: {}", self.nodes[*index].name, path, error); }
        }
        replies
    }

    // The protocol handlers are synchronous (they run straight on the connection's buffers), so a
    // command for another node parks this worker thread while the owner answers.
    fn wait<F: std::future::Future>(future: F) -> F::Output {
        tokio::task::block_in_place(|| tokio::runtime::Handle::current().block_on(future))
    }

    // One text-protocol command run on node `index`: Some(raw reply), None if it is unreachable.
    fn exec_on(&self, index: usize, command: &serde_json::Value) -> Option<Vec<u8>> {
        match Self::wait(self.send(index, reqwest::Method::POST, "/cluster/exec", command.to_string().into_bytes())) {
            Ok((200, reply)) => Some(reply),
            Ok((status, _)) => { warn!("Cluster node '{}' refused a forwarded command (HTTP {}). Is cluster.secret the same on every node?", self.nodes[index].name, status); None }
            Err(error) => { warn!("Cluster node '{}' is unreachable: {}", self.nodes[index].name, error); None }
        }
    }

    // The same command on every other node; unreachable nodes are skipped.
    fn exec_on_peers(self: &Arc<Self>, command: &serde_json::Value) -> Vec<Vec<u8>> {
        Self::wait(self.ask_peers(reqwest::Method::POST, "/cluster/exec", command.to_string().as_bytes()))
            .into_iter().filter_map(|(_, reply)| reply.ok().filter(|(status, _)| *status == 200).map(|(_, body)| body)).collect()
    }

    // TagCache TCP protocol. True = the reply has been written; false = run the command locally.
    fn route_tcp(self: &Arc<Self>, cache: &Cache, line: &str, out: &mut Vec<u8>) -> bool {
        let mut parts = line.splitn(3, '\t');
        let verb = parts.next().unwrap_or("").to_ascii_uppercase();
        match verb.as_str() {
            "GET" | "PUT" | "ADD" | "INCR" | "DECR" | "DEL" => {
                let owner = match parts.next() { Some(key) if !key.is_empty() => self.owner(key), _ => return false };
                if owner == self.me { return false; }
                match self.exec_on(owner, &serde_json::json!({"tcp": line})) {
                    Some(reply) => out.extend_from_slice(&reply),
                    None => out.extend_from_slice(b"ERR node_unreachable"),
                }
            }
            // Counts ("INV_TAG\t3") are added up; key lists ("KEYS\ta,b") are joined
            "INV_TAG" | "INV_TAGS_ANY" | "INV_TAGS_ALL" | "INV_KEYS" | "FLUSH" | "KEYS_BY_TAG" | "KEYS" => {
                let mut local = Vec::new();
                exec_tcp_local(cache, line, &mut local);
                let local = String::from_utf8_lossy(&local).into_owned();
                let Some((label, mine)) = local.split_once('\t').filter(|_| !local.starts_with("ERR")) else {
                    out.extend_from_slice(local.as_bytes()); // an error in the command itself: same on every node
                    return true;
                };
                let replies = self.exec_on_peers(&serde_json::json!({"tcp": line}));
                let theirs = replies.iter().filter_map(|reply| std::str::from_utf8(reply).ok()?.split_once('\t').map(|(_, rest)| rest));
                let merged = if label == "KEYS" {
                    std::iter::once(mine).chain(theirs).filter(|keys| !keys.is_empty()).collect::<Vec<_>>().join(",")
                } else {
                    std::iter::once(mine).chain(theirs).filter_map(|count| count.parse::<u64>().ok()).sum::<u64>().to_string()
                };
                let _ = write!(out, "{}\t{}", label, merged);
            }
            _ => return false, // STATS and unknown commands: this node only
        }
        true
    }

    // Redis protocol. True = the reply has been written; false = run the command locally.
    fn route_resp<A: AsRef<[u8]>>(self: &Arc<Self>, cache: &Cache, auth: &AuthState, raw_args: &[A], out: &mut Vec<u8>) -> bool {
        let Ok(args) = raw_args.iter().map(|a| std::str::from_utf8(a.as_ref())).collect::<Result<SmallVec<[&str; 8]>, _>>() else { return false };
        let name = args[0].to_ascii_uppercase();
        let keys: SmallVec<[&str; 8]> = match name.as_str() {
            "GET" | "SET" | "STRLEN" | "TYPE" | "SETNX" | "SETEX" | "PSETEX" | "GETDEL" | "INCR" | "DECR" | "INCRBY" | "DECRBY"
            | "EXPIRE" | "PEXPIRE" | "PERSIST" | "TTL" | "PTTL" | "TC.TAG" => args.iter().skip(1).take(1).copied().collect(),
            "MGET" | "DEL" | "UNLINK" | "EXISTS" => args[1..].iter().copied().collect(),
            "MSET" => args[1..].iter().step_by(2).copied().collect(),
            "CLUSTER" => { self.cluster_command(&args, out); return true; }
            "READONLY" | "READWRITE" | "ASKING" => { resp_ok(out); return true; }
            // Every node holds part of the answer. (KEYS, SCAN and DBSIZE stay per node, as in Redis Cluster.)
            "TC.INVTAG" | "TC.KEYS" | "FLUSHDB" | "FLUSHALL" => {
                let mut local = Vec::new();
                exec_resp_local(cache, auth, &mut true, raw_args, &mut local);
                if !matches!(local.first(), Some(b':' | b'*')) {
                    if local.first() == Some(&b'+') { self.exec_on_peers(&serde_json::json!({"resp": args.as_slice()})); }
                    out.extend_from_slice(&local); // +OK, or an error in the command itself
                    return true;
                }
                // ":<n>\r\n" replies are added up; "*<n>\r\n<items>" replies are concatenated
                let (kind, mut total, mut items) = (local[0], 0u64, Vec::new());
                let replies = self.exec_on_peers(&serde_json::json!({"resp": args.as_slice()}));
                for reply in std::iter::once(&local).chain(&replies).filter(|reply| reply.first() == Some(&kind)) {
                    let Some(end) = reply.windows(2).position(|pair| pair == b"\r\n") else { continue };
                    total += std::str::from_utf8(&reply[1..end]).ok().and_then(|n| n.parse::<u64>().ok()).unwrap_or(0);
                    items.extend_from_slice(&reply[end + 2..]);
                }
                let _ = write!(out, "{}{}\r\n", kind as char, total);
                out.extend_from_slice(&items);
                return true;
            }
            _ => return false,
        };
        let Some(first) = keys.first() else { return false }; // wrong arity: the local handler words the error
        let owner = self.owner(first);
        if keys.iter().any(|key| self.owner(key) != owner) {
            resp_err(out, "CROSSSLOT Keys in request don't hash to the same slot");
            return true;
        }
        if owner == self.me { return false; }
        match self.exec_on(owner, &serde_json::json!({"resp": args.as_slice()})) {
            Some(reply) => out.extend_from_slice(&reply),
            None => resp_err(out, "CLUSTERDOWN The node that owns this key is unreachable"),
        }
        true
    }

    // CLUSTER SLOTS | SHARDS | NODES | INFO | MYID | KEYSLOT: what Redis Cluster clients ask to learn the layout.
    fn cluster_command(&self, args: &[&str], out: &mut Vec<u8>) {
        let count = self.nodes.len();
        match args.get(1).map(|sub| sub.to_ascii_uppercase()).as_deref() {
            Some("SLOTS") => {
                let _ = write!(out, "*{}\r\n", count);
                for (index, node) in self.nodes.iter().enumerate() {
                    let (first, last) = self.slot_range(index);
                    let _ = write!(out, "*3\r\n:{}\r\n:{}\r\n*3\r\n", first, last);
                    resp_bulk(out, &node.host);
                    resp_int(out, node.redis_port as i64);
                    resp_bulk(out, &self.node_id(index));
                }
            }
            Some("SHARDS") => {
                let _ = write!(out, "*{}\r\n", count);
                for (index, node) in self.nodes.iter().enumerate() {
                    let (first, last) = self.slot_range(index);
                    let _ = write!(out, "*4\r\n$5\r\nslots\r\n*2\r\n:{}\r\n:{}\r\n$5\r\nnodes\r\n*1\r\n*14\r\n", first, last);
                    for (field, value) in [("id", self.node_id(index)), ("port", String::new()), ("ip", node.host.clone()), ("endpoint", node.host.clone()),
                                           ("role", "master".into()), ("replication-offset", String::new()), ("health", "online".into())] {
                        resp_bulk(out, field);
                        match field { "port" => resp_int(out, node.redis_port as i64), "replication-offset" => resp_int(out, 0), _ => resp_bulk(out, &value) }
                    }
                }
            }
            Some("NODES") => {
                let lines: String = self.nodes.iter().enumerate().map(|(index, node)| {
                    let (first, last) = self.slot_range(index);
                    format!("{} {}:{}@{} {} - 0 0 {} connected {}-{}\n", self.node_id(index), node.host, node.redis_port, node.redis_port as u32 + 10000,
                        if index == self.me { "myself,master" } else { "master" }, index + 1, first, last)
                }).collect();
                resp_bulk(out, &lines);
            }
            Some("INFO") => resp_bulk(out, &format!("cluster_state:ok\r\ncluster_slots_assigned:{0}\r\ncluster_slots_ok:{0}\r\ncluster_slots_pfail:0\r\ncluster_slots_fail:0\r\ncluster_known_nodes:{1}\r\ncluster_size:{1}\r\ncluster_current_epoch:1\r\ncluster_my_epoch:1\r\n", CLUSTER_SLOTS, count)),
            Some("MYID") => resp_bulk(out, &self.node_id(self.me)),
            Some("KEYSLOT") if args.len() == 3 => resp_int(out, Self::slot(args[2]) as i64),
            _ => resp_err(out, "ERR unknown CLUSTER subcommand (TagCache supports SLOTS, SHARDS, NODES, INFO, MYID and KEYSLOT)"),
        }
    }
}

// How the cluster layer treats an HTTP request.
enum ClusterRoute {
    Local,       // this node only (health, login, the dashboard files, node-to-node requests)
    Key(String), // goes to the key's owner; the key is in the path
    BodyKey,     // goes to the key's owner; the key is the "key" field of the JSON body
    Count,       // every node; "count" fields are added up
    Items,       // every node; "items" arrays are joined
    Keys,        // every node; "keys" arrays are joined
    Stats,       // every node; counters are added up
    Everywhere,  // a setting: applied on every node, this node's answer returned
    Rotate,      // new credentials: created here, then copied to every node
}

fn cluster_route(method: &Method, path: &str) -> ClusterRoute {
    use ClusterRoute::*;
    // A key is one path segment; "/" inside a key arrives percent-encoded, so /keys/bulk/get is not a key
    let key = |rest: &str| if rest.is_empty() || rest.contains('/') { Local } else { Key(percent_decode(rest)) };
    match (method.as_str(), path) {
        ("GET", p) if p.starts_with("/get/") => key(&p[5..]),
        ("GET" | "PUT" | "DELETE", p) if p.starts_with("/keys/") => key(&p[6..]),
        ("POST", "/put" | "/add" | "/incr" | "/decr" | "/invalidate-key") => BodyKey,
        ("POST", "/invalidate-tag" | "/invalidate/tags" | "/invalidate/keys" | "/keys/bulk/delete" | "/flush") => Count,
        ("POST", "/keys/bulk/get") => Items,
        ("GET", "/keys-by-tag" | "/keys") | ("POST", "/search") => Keys,
        ("GET", "/stats") => Stats,
        ("PUT", "/config/eviction") | ("POST", "/auth/change_password" | "/auth/reset") => Everywhere,
        ("POST", "/auth/rotate") => Rotate,
        _ => Local,
    }
}

// %XX escapes to bytes (what axum does for path parameters); malformed escapes are kept as written.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let (mut decoded, mut i) = (Vec::with_capacity(bytes.len()), 0);
    while i < bytes.len() {
        let escape = (bytes[i] == b'%').then(|| text.get(i + 1..i + 3).and_then(|hex| u8::from_str_radix(hex, 16).ok())).flatten();
        match escape { Some(byte) => { decoded.push(byte); i += 3; } None => { decoded.push(bytes[i]); i += 1; } }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

fn json_response(status: StatusCode, body: Vec<u8>) -> axum::response::Response {
    (status, [(header::CONTENT_TYPE, "application/json")], body).into_response()
}

// HTTP routing for a cluster node (only installed when [cluster] is configured).
async fn cluster_layer(State(state): State<Arc<AppState>>, request: axum::extract::Request, next: axum::middleware::Next) -> axum::response::Response {
    let Some(cluster) = state.cluster.as_ref() else { return next.run(request).await };
    if cluster.is_internal(request.headers()) { return next.run(request).await; } // already routed by another node
    let route = cluster_route(request.method(), request.uri().path());
    if matches!(route, ClusterRoute::Local) { return next.run(request).await; }
    // The client is checked here, once; the other nodes trust the cluster secret
    if !is_authorized(request.headers(), &state.auth) { return unauthorized().into_response(); }

    let (parts, body) = request.into_parts();
    let Ok(body) = axum::body::to_bytes(body, cluster.max_body).await else {
        return json_response(StatusCode::PAYLOAD_TOO_LARGE, br#"{"ok":false,"error":"body_too_large"}"#.to_vec());
    };
    let method = reqwest::Method::from_bytes(parts.method.as_str().as_bytes()).unwrap_or(reqwest::Method::GET);
    let target = parts.uri.path_and_query().map_or_else(|| parts.uri.path().to_string(), |pq| pq.as_str().to_string());
    let query = parts.uri.query().unwrap_or("").to_string();
    let run_here = |body: &axum::body::Bytes| next.run(axum::extract::Request::from_parts(parts, axum::body::Body::from(body.clone())));

    // One key: answer here if it is ours, otherwise pass the request to its owner unchanged
    let key = match &route {
        ClusterRoute::Key(key) => Some(key.clone()),
        ClusterRoute::BodyKey => serde_json::from_slice::<serde_json::Value>(&body).ok().and_then(|json| json.get("key")?.as_str().map(String::from)),
        _ => None,
    };
    if matches!(route, ClusterRoute::Key(_) | ClusterRoute::BodyKey) {
        let owner = match key { Some(key) => cluster.owner(&key), None => cluster.me }; // no key: the handler words the error
        if owner == cluster.me { return run_here(&body).await; }
        return match cluster.send(owner, method, &target, body.to_vec()).await {
            Ok((status, reply)) => json_response(StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_GATEWAY), reply),
            Err(error) => {
                warn!("Cluster node '{}' is unreachable: {}", cluster.nodes[owner].name, error);
                json_response(StatusCode::SERVICE_UNAVAILABLE, serde_json::json!({"ok": false, "error": "node_unreachable", "node": cluster.nodes[owner].name}).to_string().into_bytes())
            }
        };
    }

    // Every node: answer locally first (a request this node rejects would be rejected everywhere)
    let local = run_here(&body).await;
    let status = local.status();
    let Ok(local) = axum::body::to_bytes(local.into_body(), usize::MAX).await else { return StatusCode::INTERNAL_SERVER_ERROR.into_response() };
    let Some(mut merged) = serde_json::from_slice::<serde_json::Value>(&local).ok().filter(|_| status.is_success()) else {
        return json_response(status, local.to_vec());
    };
    let replies = match route {
        ClusterRoute::Rotate => {
            let credentials = serde_json::json!({"username": merged["username"], "password": merged["password"]});
            cluster.ask_peers(reqwest::Method::POST, "/cluster/credentials", credentials.to_string().as_bytes()).await
        }
        _ => cluster.ask_peers(method, &target, &body).await,
    };
    let mut unreachable = Vec::new();
    let mut theirs = Vec::new();
    for (index, reply) in replies {
        match reply.ok().filter(|(status, _)| (200..300).contains(status)).and_then(|(_, body)| serde_json::from_slice::<serde_json::Value>(&body).ok()) {
            Some(json) => theirs.push(json),
            None => unreachable.push(cluster.nodes[index].name.clone()),
        }
    }
    let total = |field: &str, mine: &serde_json::Value| mine[field].as_u64().unwrap_or(0) + theirs.iter().map(|t| t[field].as_u64().unwrap_or(0)).sum::<u64>();
    let joined = |field: &str, mine: &serde_json::Value| -> Vec<serde_json::Value> {
        std::iter::once(mine).chain(&theirs).filter_map(|json| json[field].as_array()).flatten().cloned().collect()
    };
    match route {
        ClusterRoute::Count => merged["count"] = total("count", &merged).into(),
        ClusterRoute::Items => merged["items"] = joined("items", &merged).into(),
        ClusterRoute::Keys => {
            let mut keys = joined("keys", &merged);
            // Listings are newest first; /keys-by-tag returns bare names in no particular order
            keys.sort_by_key(|entry| std::cmp::Reverse(entry["created_ms"].as_u64().unwrap_or(0)));
            let limit = match parts_limit(&query, &body) { Some(limit) => limit, None if target.starts_with("/search") => 100, None => usize::MAX };
            keys.truncate(limit);
            merged["keys"] = keys.into();
        }
        ClusterRoute::Stats => {
            for field in ["hits", "misses", "puts", "invalidations", "items", "bytes", "tags", "evictions", "used_memory", "max_memory", "shard_count"] {
                merged[field] = total(field, &merged).into();
            }
            for field in ["shard_items", "shard_bytes"] { merged[field] = joined(field, &merged).into(); }
            let (hits, misses) = (merged["hits"].as_u64().unwrap_or(0), merged["misses"].as_u64().unwrap_or(0));
            merged["hit_ratio"] = (if hits + misses > 0 { hits as f64 / (hits + misses) as f64 } else { 0.0 }).into();
            merged["nodes"] = cluster.nodes.len().into();
        }
        _ => {}
    }
    if !unreachable.is_empty() { merged["unreachable"] = unreachable.into(); }
    json_response(status, merged.to_string().into_bytes())
}

// The "limit" a listing asked for: ?limit=N in the query, or "limit" in a JSON body.
fn parts_limit(query: &str, body: &[u8]) -> Option<usize> {
    query.split('&').find_map(|pair| pair.strip_prefix("limit=")?.parse().ok())
        .or_else(|| serde_json::from_slice::<serde_json::Value>(body).ok()?.get("limit")?.as_u64().map(|n| n as usize))
}

// POST /cluster/exec {"resp": [args]} | {"tcp": "line"}: node-to-node only. Runs one text-protocol
// command on this node's own data and returns the raw reply.
async fn cluster_exec_handler(State(state): State<Arc<AppState>>, headers: axum::http::HeaderMap, Json(body): Json<serde_json::Value>) -> axum::response::Response {
    if !state.cluster.as_ref().is_some_and(|c| c.is_internal(&headers)) { return StatusCode::FORBIDDEN.into_response(); }
    let mut out = Vec::new();
    if let Some(args) = body["resp"].as_array() {
        let args: Vec<&str> = args.iter().filter_map(|a| a.as_str()).collect();
        if !args.is_empty() { exec_resp_local(&state.cache, &state.auth, &mut true, &args, &mut out); }
    } else if let Some(line) = body["tcp"].as_str() {
        exec_tcp_local(&state.cache, line, &mut out);
    }
    out.into_response()
}

// POST /cluster/credentials {username, password}: node-to-node only. Installs credentials rotated on another node.
async fn cluster_credentials_handler(State(state): State<Arc<AppState>>, headers: axum::http::HeaderMap, Json(body): Json<LoginBody>) -> axum::response::Response {
    if !state.cluster.as_ref().is_some_and(|c| c.is_internal(&headers)) { return StatusCode::FORBIDDEN.into_response(); }
    state.auth.set_credentials(Credentials { username: body.username, password: body.password });
    ResponseJson(serde_json::json!({"success": true})).into_response()
}

// GET /cluster -> the nodes, which slots each owns, and whether each answers.
async fn cluster_status_handler(State(state): State<Arc<AppState>>, _auth: Authenticated) -> ResponseJson<serde_json::Value> {
    let Some(cluster) = state.cluster.as_ref() else { return ResponseJson(serde_json::json!({"enabled": false, "nodes": []})) };
    let replies = cluster.ask_peers(reqwest::Method::GET, "/stats", &[]).await;
    let nodes: Vec<serde_json::Value> = cluster.nodes.iter().enumerate().map(|(index, node)| {
        let stats = if index == cluster.me {
            Some(serde_json::json!({"items": state.cache.len(), "used_memory": state.cache.used_memory(), "max_memory": state.cache.eviction().0}))
        } else {
            replies.iter().find(|(i, _)| *i == index).and_then(|(_, reply)| reply.as_ref().ok()).filter(|(status, _)| *status == 200)
                .and_then(|(_, body)| serde_json::from_slice::<serde_json::Value>(body).ok())
        };
        let (first, last) = cluster.slot_range(index);
        serde_json::json!({
            "name": node.name, "host": node.host, "http_port": node.http_port, "tcp_port": node.tcp_port, "redis_port": node.redis_port,
            "slots": [first, last], "self": index == cluster.me, "up": stats.is_some(),
            "items": stats.as_ref().map(|s| s["items"].clone()), "used_memory": stats.as_ref().map(|s| s["used_memory"].clone()),
            "max_memory": stats.as_ref().map(|s| s["max_memory"].clone()),
        })
    }).collect();
    ResponseJson(serde_json::json!({"enabled": true, "node": cluster.nodes[cluster.me].name, "nodes": nodes}))
}

// Build the Axum HTTP router configuration.
pub fn build_app(app_state: Arc<AppState>, allowed_origin: Option<String>, max_body_bytes: usize) -> anyhow::Result<Router> {
    let router = Router::new()
        // Each route maps path + method to handler. State cloned into each closure.
        .route("/put", post(put_handler))
        .route("/add", post(add_handler))
        .route("/incr", post(increment_handler))
        .route("/decr", post(decrement_handler))
        .route("/get/{key}", get(get_handler))
        .route("/keys-by-tag", get(keys_by_tag_handler))
        .route("/invalidate-key", post(invalidate_key_handler))
        .route("/invalidate-tag", post(invalidate_tag_handler))
        .route("/flush", post(flush_handler))
        .route("/config/eviction", get(get_eviction_handler).put(put_eviction_handler))
        .route("/stats", get(stats_handler))
        // RESTful routes
        .route("/keys/{key}", get(rest_get_key).put(rest_put_key).delete(rest_delete_key))
        .route("/search", post(search_handler))
        .route("/keys", get(list_keys_handler))
        .route("/invalidate/tags", post(invalidate_tags_handler))
        .route("/invalidate/keys", post(invalidate_keys_handler))
        .route("/keys/bulk/get", post(bulk_get_handler))
        .route("/keys/bulk/delete", post(invalidate_keys_handler))
        // auth endpoints
        .route("/auth/login", post(login_handler))
        .route("/auth/rotate", post(rotate_handler))
        .route("/auth/change_password", post(change_password_handler))
        .route("/auth/reset", post(reset_credentials_handler))
        .route("/health", get(health_handler))
        .route("/system", get(system_handler))
        .route("/cluster", get(cluster_status_handler))
        .route("/cluster/exec", post(cluster_exec_handler))
        .route("/cluster/credentials", post(cluster_credentials_handler))
        // Serve the React UI for all other routes (SPA routing)
        .fallback(static_handler);
    // Only a cluster node pays for the routing layer
    let router = match app_state.cluster {
        Some(_) => router.layer(axum::middleware::from_fn_with_state(app_state.clone(), cluster_layer)),
        None => router,
    }.with_state(app_state);

    // CORS: allow specified origin or fallback * (dev). Allow auth headers, but never ambient browser credentials.
    let cors = match allowed_origin {
        Some(origin) => CorsLayer::permissive().allow_origin(
            origin.parse::<axum::http::HeaderValue>().map_err(|_| anyhow::anyhow!("allowed_origin {:?} is not a valid origin", origin))?),
        None => CorsLayer::permissive(),
    };
    // The dashboard must not be framed by other sites (clickjacking) or have its files MIME-sniffed.
    let harden = axum::middleware::map_response(|mut res: axum::response::Response| async move {
        res.headers_mut().insert(header::X_FRAME_OPTIONS, axum::http::HeaderValue::from_static("DENY"));
        res.headers_mut().insert(header::X_CONTENT_TYPE_OPTIONS, axum::http::HeaderValue::from_static("nosniff"));
        res
    });
    Ok(router.layer(DefaultBodyLimit::max(max_body_bytes)).layer(harden).layer(cors))
}

// RFC 3339 UTC timestamp, e.g. 2025-01-31T23:59:59.123456+00:00 (std only; civil-from-days algorithm)
fn rfc3339_utc(t: SystemTime) -> String {
    let since_epoch = t.duration_since(UNIX_EPOCH).unwrap_or_default();
    let (days, secs) = ((since_epoch.as_secs() / 86_400) as i64, since_epoch.as_secs() % 86_400);
    let z = days + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:06}+00:00", year, month, day, secs / 3600, secs % 3600 / 60, secs % 60, since_epoch.subsec_micros())
}

async fn health_handler() -> ResponseJson<serde_json::Value> { ResponseJson(serde_json::json!({"status":"ok","time": rfc3339_utc(SystemTime::now())})) }

// Host CPU / memory for the dashboard gauges (shown after sign-in).
async fn system_handler(State(state): State<Arc<AppState>>, _auth: Authenticated) -> ResponseJson<serde_json::Value> {
    let mut system = state.system.lock();
    system.refresh_cpu_all(); // Refresh CPU usage
    system.refresh_memory(); // Refresh memory usage

    let cpu_cores: Vec<serde_json::Value> = system.cpus()
        .iter()
        .enumerate()
        .map(|(idx, cpu)| serde_json::json!({
            "core": idx,
            "name": cpu.name(),
            "usage": cpu.cpu_usage(),
            "frequency": cpu.frequency()
        }))
        .collect();

    // Calculate global CPU usage as average of all cores
    let global_cpu_usage = if system.cpus().is_empty() {
        0.0
    } else {
        system.cpus().iter().map(|cpu| cpu.cpu_usage()).sum::<f32>() / system.cpus().len() as f32
    };

    ResponseJson(serde_json::json!({
        "cpu_cores": cpu_cores,
        "core_count": system.cpus().len(),
        "global_cpu_usage": global_cpu_usage,
        "total_memory": system.total_memory(),
        "used_memory": system.used_memory(),
        "timestamp": rfc3339_utc(SystemTime::now())
    }))
}

// Lightweight listing of all keys with metadata (newest first). Scans the whole cache.
async fn list_keys_handler(State(state): State<Arc<AppState>>, _auth: Authenticated) -> ResponseJson<serde_json::Value> {
    let mut rows: Vec<(Option<u64>, serde_json::Value)> = Vec::new();
    state.cache.for_each_live(|key, entry| {
        let created_ms = entry.created_ms();
        rows.push((created_ms, serde_json::json!({
            "key": key.as_str(),
            "size": entry.value.len(),
            "ttl": entry.remaining_ttl_ms(),
            "tags": entry.tag_names(),
            "created_ms": created_ms
        })));
    });
    rows.sort_by(|a, b| b.0.cmp(&a.0));
    let keys: Vec<serde_json::Value> = rows.into_iter().map(|(_, row)| row).collect();
    ResponseJson(serde_json::json!({"keys": keys}))
}

// =============================
// TCP PROTOCOL IMPLEMENTATION
// Custom lightweight line protocol for lower overhead than HTTP/JSON.
// =============================
// "-" (or nothing) means "no TTL"; anything else must be a whole number of milliseconds.
fn parse_ttl(field: &str) -> Result<Option<Duration>, &'static str> {
    if field == "-" || field.is_empty() { return Ok(None); }
    field.parse::<u64>().map(|ms| Some(Duration::from_millis(ms))).map_err(|_| "invalid_ttl")
}

// Comma separated list; "-" (or nothing) means empty.
fn parse_list(field: &str, trim: bool) -> impl Iterator<Item = &str> {
    let field = if field == "-" { "" } else { field };
    field.split(',').map(move |s| if trim { s.trim() } else { s }).filter(|s| !s.is_empty())
}

fn parse_tags(field: &str, trim: bool) -> Vec<Tag> { parse_list(field, trim).map(Tag::new).collect() }

// Execute one protocol line and append the response (without the trailing newline) to `out`.
fn exec_tcp_command(cache: &Cache, line: &str, out: &mut Vec<u8>) {
    if let Some(cluster) = cache.cluster.get() { if cluster.route_tcp(cache, line, out) { return; } }
    exec_tcp_local(cache, line, out)
}

// Runs a command against this server's own data (no cluster routing).
fn exec_tcp_local(cache: &Cache, line: &str, out: &mut Vec<u8>) {
    let mut parts = line.splitn(5, '\t');          // Split into at most 5 segments by TAB
    // Command verb, upper-cased on the stack (case-insensitive, no allocation)
    let verb = parts.next().unwrap_or("").as_bytes();
    let mut upper = [0u8; 16];
    let cmd = if verb.len() <= upper.len() {
        upper[..verb.len()].copy_from_slice(verb);
        upper[..verb.len()].make_ascii_uppercase();
        &upper[..verb.len()]
    } else { &upper[..0] };

    let mut reply = |text: std::fmt::Arguments| { let _ = out.write_fmt(text); };
    match cmd {
        // GET <key>
        b"GET" => match parts.next() {
            Some(k) => {
                // Copy the value straight from the map into the response buffer
                let hit = cache.get_with(k, |value| { out.extend_from_slice(b"VALUE\t"); out.extend_from_slice(value.as_bytes()); });
                if hit.is_none() { out.extend_from_slice(b"NF"); }
            }
            None => out.extend_from_slice(b"ERR missing_key"),
        },
        // PUT <key> <ttl_ms|-> <tag1,tag2|-> <value>
        // ADD <key> <ttl_ms|-> <tag1,tag2|-> <value> - atomic add (fails if key exists)
        b"PUT" | b"ADD" => match parts.next() {
            Some(k) if !k.is_empty() => {                   // Validate non-empty key
                let ttl_part = parts.next().unwrap_or("-"); // TTL field
                let tags_part = parts.next().unwrap_or("-"); // Tags list
                let value = parts.next().unwrap_or("");      // Remaining value (may contain tabs, not newlines)
                let result = parse_ttl(ttl_part).and_then(|ttl| {
                    let (key, value, tags) = (Key::new(k), value.to_string(), parse_tags(tags_part, false));
                    if cmd == b"PUT" {
                        cache.put(key, value, tags, ttl).map(|_| "OK")
                    } else {
                        cache.add(key, value, tags, ttl).map(|added| if added { "ADDED" } else { "EXISTS" })
                    }
                });
                match result { Ok(text) => reply(format_args!("{}", text)), Err(code) => reply(format_args!("ERR {}", code)) }
            }
            _ => reply(format_args!("ERR missing_key")),
        },
        // INCR <key> [by] [ttl_ms|-] [tag1,tag2|-] - atomic increment (by defaults to 1)
        // DECR <key> [by] [ttl_ms|-] [tag1,tag2|-] - atomic decrement (by defaults to 1)
        b"INCR" | b"DECR" => match parts.next() {
            Some(k) if !k.is_empty() => {
                let by_part = parts.next().unwrap_or("1");     // Amount (default 1)
                let ttl_part = parts.next().unwrap_or("-");    // TTL field
                let tags_part = parts.next().unwrap_or("-");   // Tags list
                let by = if by_part == "-" || by_part.is_empty() { Ok(1) } else { by_part.parse::<i64>().map_err(|_| "invalid_amount".to_string()) };
                let result = by.and_then(|by| {
                    let ttl = parse_ttl(ttl_part)?;
                    let (key, tags) = (Key::new(k), parse_tags(tags_part, false));
                    if cmd == b"INCR" { cache.increment(key, by, tags, ttl) } else { cache.decrement(key, by, tags, ttl) }
                });
                match result { Ok(new_value) => reply(format_args!("VALUE\t{}", new_value)), Err(error) => reply(format_args!("ERR {}", error)) }
            }
            _ => reply(format_args!("ERR missing_key")),
        },
        // DEL <key>
        b"DEL" => match parts.next() {
            Some(k) => reply(format_args!("{}", if cache.invalidate_key(&Key::new(k)) { "DEL ok" } else { "DEL nf" })),
            None => reply(format_args!("ERR missing_key")),
        },
        // INV_TAG <tag>
        b"INV_TAG" => match parts.next() {
            Some(t) => reply(format_args!("INV_TAG\t{}", cache.invalidate_tag(&Tag::new(t)))),
            None => reply(format_args!("ERR missing_tag")),
        },
        // INV_TAGS_ANY <tag1,tag2,tag3> - invalidate keys with ANY of the tags
        // INV_TAGS_ALL <tag1,tag2,tag3> - invalidate keys with ALL of the tags
        b"INV_TAGS_ANY" | b"INV_TAGS_ALL" => match parts.next() {
            Some(tags_str) if !tags_str.is_empty() => {
                let tags = parse_tags(tags_str, true);
                if tags.is_empty() {
                    reply(format_args!("ERR empty_tags"))
                } else if cmd == b"INV_TAGS_ANY" {
                    reply(format_args!("INV_TAGS_ANY\t{}", cache.invalidate_tags_any(&tags)))
                } else {
                    reply(format_args!("INV_TAGS_ALL\t{}", cache.invalidate_tags_all(&tags)))
                }
            }
            _ => reply(format_args!("ERR missing_tags")),
        },
        // INV_KEYS <key1,key2,key3> - invalidate multiple keys by name
        b"INV_KEYS" => match parts.next() {
            Some(keys_str) if !keys_str.is_empty() => {
                let mut keys = parse_list(keys_str, true).peekable();
                if keys.peek().is_none() {
                    reply(format_args!("ERR empty_keys"))
                } else {
                    reply(format_args!("INV_KEYS\t{}", keys.filter(|k| cache.invalidate_key(&Key::new(k))).count()))
                }
            }
            _ => reply(format_args!("ERR missing_keys")),
        },
        // KEYS_BY_TAG <tag>  (alias KEYS <tag>)
        b"KEYS_BY_TAG" | b"KEYS" => match parts.next() {
            Some(t) => {
                let keys = cache.get_keys_by_tag(&Tag::new(t));
                reply(format_args!("KEYS\t{}", keys.iter().map(Key::as_str).collect::<Vec<_>>().join(",")))
            }
            None => reply(format_args!("ERR missing_tag")),
        },
        // STATS => summary counters
        b"STATS" => {
            let s = cache.get_stats();
            let hit_ratio = if s.hits + s.misses > 0 { s.hits as f64 / (s.hits + s.misses) as f64 } else { 0.0 };
            reply(format_args!("STATS\t{}\t{}\t{}\t{}\t{:.6}", s.hits, s.misses, s.puts, s.invalidations, hit_ratio))
        }
        // FLUSH => remove every entry
        b"FLUSH" => reply(format_args!("FLUSH\t{}", cache.flush_all())),
        _ => reply(format_args!("ERR unknown_command")),            // Fallback for unrecognized commands
    }
}

// One task per connection. Responses are buffered and written with a single syscall once the
// client has no further complete command waiting, so pipelined commands are answered in batches.
// `AUTH <password>` or `AUTH <username> <password>` on the TagCache TCP protocol.
// None = not an AUTH command, Some(ok) = AUTH with right / wrong credentials.
fn tcp_auth(auth: &AuthState, command: &str) -> Option<bool> {
    let mut parts = command.splitn(3, '\t');
    if !parts.next()?.eq_ignore_ascii_case("AUTH") { return None; }
    if !auth.tcp_require_auth { return Some(true); } // auth is off: accept, so clients configured with credentials still work
    Some(match (parts.next(), parts.next()) {
        (Some(user), Some(pass)) => auth.validate_basic(user, pass),
        (Some(pass), None) => ct_eq(&auth.credentials.read().password, pass),
        _ => false,
    })
}

async fn handle_tcp_client(cache: Arc<Cache>, auth: Arc<AuthState>, mut stream: TcpStream) {
    // Authentication is per connection: once `authed` is set, each command costs one branch on a local bool.
    let mut authed = !auth.tcp_require_auth;
    const FLUSH_AT: usize = 64 * 1024;                  // Cap on buffered responses
    let max_line = cache.max_line_len();
    let (r, mut w) = stream.split();                    // Split into read and write halves (independent borrowing)
    let mut reader = BufReader::with_capacity(16 * 1024, r); // Buffer reads line-by-line
    let mut line = String::new();                       // Reusable line buffer
    let mut out: Vec<u8> = Vec::with_capacity(4096);    // Reusable response buffer
    loop {
        line.clear();
        // take() bounds how much one line may buffer: a client cannot exhaust memory by never sending '\n'
        match (&mut reader).take(max_line as u64).read_line(&mut line).await {
            Ok(n) if n > 0 => {}
            _ => break,                                 // EOF, IO error or invalid UTF-8 => drop the connection
        }
        if !line.ends_with('\n') && line.len() >= max_line {
            out.extend_from_slice(b"ERR line_too_long\n"); // Cannot resynchronise mid-line: answer and close
            let _ = w.write_all(&out).await;
            break;
        }
        let command = line.trim_end_matches(['\n', '\r']); // Strip CR/LF
        if !command.is_empty() {                        // Ignore empty lines
            // Only commands starting with 'A'/'a' (AUTH, ADD) take the slower AUTH check
            if authed && command.as_bytes()[0] | 0x20 != b'a' {
                exec_tcp_command(&cache, command, &mut out);
            } else {
                match tcp_auth(&auth, command) {
                    Some(true) => { authed = true; out.extend_from_slice(b"OK"); }
                    Some(false) => out.extend_from_slice(b"ERR invalid_credentials"),
                    None if authed => exec_tcp_command(&cache, command, &mut out),
                    None => out.extend_from_slice(b"ERR unauthorized"),
                }
            }
            out.push(b'\n');                            // Terminate response line
        }
        if !out.is_empty() && (out.len() >= FLUSH_AT || !reader.buffer().contains(&b'\n')) {
            if w.write_all(&out).await.is_err() { break; }
            out.clear();
        }
    }
    let _ = w.shutdown().await;                         // Try to close write half cleanly
}

// Accept loop shared by the TagCache protocol port and the Redis-compatible port.
async fn serve_tcp<F, Fut>(name: &str, bind: std::net::IpAddr, port: u16, perf_config: PerformanceConfig, handle: F) -> anyhow::Result<()>
where F: Fn(TcpStream) -> Fut, Fut: std::future::Future<Output = ()> + Send + 'static {
    let listener = TcpListener::bind((bind, port)).await?;
    info!("{} protocol listening on {} (nodelay: {}, keepalive: {}s, max connections: {})", name, port, perf_config.tcp_nodelay, perf_config.tcp_keepalive_seconds, perf_config.max_connections);
    // One permit per live connection; at the cap new clients wait in the kernel backlog
    let permits = Arc::new(tokio::sync::Semaphore::new(perf_config.max_connections));
    loop {                                                      // Accept loop
        let permit = permits.clone().acquire_owned().await?;
        let sock = match listener.accept().await {              // Wait for next connection
            Ok((sock, _)) => sock,
            Err(e) => {
                // e.g. out of file descriptors: back off and keep serving instead of dying
                warn!("{} accept failed: {}", name, e);
                time::sleep(Duration::from_millis(50)).await;
                continue;
            }
        };

        // Apply TCP socket options
        if perf_config.tcp_nodelay {
            if let Err(e) = sock.set_nodelay(true) {
                warn!("Failed to set TCP_NODELAY: {}", e);
            }
        }
        if perf_config.tcp_keepalive_seconds > 0 {
            let keepalive = socket2::TcpKeepalive::new().with_time(Duration::from_secs(perf_config.tcp_keepalive_seconds));
            if let Err(e) = socket2::SockRef::from(&sock).set_tcp_keepalive(&keepalive) {
                warn!("Failed to set TCP keepalive: {}", e);
            }
        }

        let client = handle(sock);
        tokio::spawn(async move {                               // Spawn independent task per client
            client.await;                                       // Handle lifecycle
            drop(permit);                                       // Free the connection slot
        });
    }
}

// =============================
// REDIS-COMPATIBLE PROTOCOL (RESP2)
// Lets Redis clients use TagCache as a string key/value cache. Only string commands exist:
// no lists, hashes, sets, pub/sub, transactions or scripting. Keys and values must be UTF-8.
// =============================
fn resp_ok(out: &mut Vec<u8>) { out.extend_from_slice(b"+OK\r\n"); }
fn resp_nil(out: &mut Vec<u8>) { out.extend_from_slice(b"$-1\r\n"); }
fn resp_int(out: &mut Vec<u8>, n: i64) { let _ = write!(out, ":{}\r\n", n); }
fn resp_err(out: &mut Vec<u8>, message: &str) { let _ = write!(out, "-{}\r\n", message); }
fn resp_bulk(out: &mut Vec<u8>, text: &str) {
    // Hand-written "$<len>\r\n<text>\r\n": this is every GET reply, so skip write!()'s formatter
    let mut digits = [0u8; 20];
    let (mut i, mut n) = (digits.len(), text.len());
    loop { i -= 1; digits[i] = b'0' + (n % 10) as u8; n /= 10; if n == 0 { break; } }
    out.reserve(text.len() + 26);
    out.push(b'$');
    out.extend_from_slice(&digits[i..]);
    out.extend_from_slice(b"\r\n");
    out.extend_from_slice(text.as_bytes());
    out.extend_from_slice(b"\r\n");
}
fn resp_array<'a>(out: &mut Vec<u8>, items: impl ExactSizeIterator<Item = &'a str>) {
    let _ = write!(out, "*{}\r\n", items.len());
    for item in items { resp_bulk(out, item); }
}

// Redis glob: `*` any run, `?` one byte, `\x` literal x. (Character classes `[..]` are not supported.)
// Runs in O(pattern x text): on a mismatch it goes back to the most recent `*` and lets it take one
// more byte. (Trying every split for every `*` recursively is exponential on patterns like `a*a*a*b`,
// which any client could send.)
fn glob_match(pattern: &[u8], text: &[u8]) -> bool {
    let (mut p, mut t) = (0, 0);
    let mut star: Option<(usize, usize)> = None; // (pattern position after the `*`, text position it has consumed up to)
    while t < text.len() {
        let step = match pattern.get(p) {
            Some(b'*') => { star = Some((p + 1, t)); p += 1; continue; }
            Some(b'?') => Some(1),
            Some(b'\\') if p + 1 < pattern.len() => (pattern[p + 1] == text[t]).then_some(2),
            Some(&c) => (c == text[t]).then_some(1),
            None => None,
        };
        match (step, star) {
            (Some(step), _) => { p += step; t += 1; }
            (None, Some((after_star, taken))) => { p = after_star; t = taken + 1; star = Some((after_star, taken + 1)); }
            (None, None) => return false,
        }
    }
    pattern[p..].iter().all(|&c| c == b'*')
}

fn keys_matching(cache: &Cache, pattern: &str) -> Vec<String> {
    let mut keys = Vec::new();
    cache.for_each_live(|key, _| if pattern == "*" || glob_match(pattern.as_bytes(), key.as_str().as_bytes()) { keys.push(key.as_str().to_string()); });
    keys
}

// Execute one Redis command and append the reply to `out`. Returns true when the connection should close.
fn exec_resp_command<A: AsRef<[u8]>>(cache: &Cache, auth: &AuthState, authed: &mut bool, raw_args: &[A], out: &mut Vec<u8>) -> bool {
    if *authed { if let Some(cluster) = cache.cluster.get() { if cluster.route_resp(cache, auth, raw_args, out) { return false; } } }
    exec_resp_local(cache, auth, authed, raw_args, out)
}

// Runs a command against this server's own data (no cluster routing).
fn exec_resp_local<A: AsRef<[u8]>>(cache: &Cache, auth: &AuthState, authed: &mut bool, raw_args: &[A], out: &mut Vec<u8>) -> bool {
    let Ok(args) = raw_args.iter().map(|a| std::str::from_utf8(a.as_ref())).collect::<Result<SmallVec<[&str; 8]>, _>>() else {
        resp_err(out, "ERR TagCache stores UTF-8 text only (binary keys/values are not supported)");
        return false;
    };
    // Upper-cased command name on the stack (no command is longer than 16 bytes; longer means unknown)
    let mut name_buf = [0u8; 16];
    let name: &str = match name_buf.get_mut(..args[0].len()) {
        Some(buf) => { buf.copy_from_slice(args[0].as_bytes()); buf.make_ascii_uppercase(); std::str::from_utf8(buf).unwrap_or("") }
        None => "",
    };
    let arity_ok = |min: usize, max: usize| (min..=max).contains(&args.len());
    let wrong_args = |out: &mut Vec<u8>| resp_err(out, &format!("ERR wrong number of arguments for '{}' command", name.to_ascii_lowercase()));
    let not_int = "ERR value is not an integer or out of range";
    // Cache errors ("key_too_long", "value is not an integer", ...) as Redis error replies
    let cache_err = |out: &mut Vec<u8>, e: &str| if e == "out_of_memory" { resp_err(out, "OOM command not allowed when used memory > 'maxmemory'.") } else { resp_err(out, &format!("ERR {}", e)) };
    let check_login = |user: Option<&str>, pass: &str| match user {
        Some(user) => auth.validate_basic(user, pass),
        None => ct_eq(&auth.credentials.read().password, pass), // AUTH <password> (pre-ACL form)
    };

    // Connection commands that work before authentication
    match name {
        "AUTH" => {
            if !arity_ok(2, 3) { wrong_args(out); return false; }
            let ok = if args.len() == 3 { check_login(Some(args[1]), args[2]) } else { check_login(None, args[1]) };
            if ok { *authed = true; resp_ok(out); } else { resp_err(out, "WRONGPASS invalid username-password pair or user is disabled."); }
            return false;
        }
        "HELLO" => {
            // RESP2 only: clients that ask for RESP3 fall back when they see NOPROTO
            if args.len() > 1 && args[1] != "2" { resp_err(out, "NOPROTO unsupported protocol version"); return false; }
            if let Some(pos) = args.iter().position(|a| a.eq_ignore_ascii_case("AUTH")) {
                if args.len() < pos + 3 || !check_login(Some(args[pos + 1]), args[pos + 2]) {
                    resp_err(out, "WRONGPASS invalid username-password pair or user is disabled.");
                    return false;
                }
                *authed = true;
            }
            let _ = write!(out, "*12\r\n");
            for (field, value) in [("server", "tagcache"), ("version", env!("CARGO_PKG_VERSION"))] { resp_bulk(out, field); resp_bulk(out, value); }
            resp_bulk(out, "proto"); resp_int(out, 2);
            for (field, value) in [("mode", "standalone"), ("role", "master")] { resp_bulk(out, field); resp_bulk(out, value); }
            resp_bulk(out, "modules"); out.extend_from_slice(b"*0\r\n");
            return false;
        }
        "QUIT" => { resp_ok(out); return true; }
        "PING" if args.len() == 1 => { out.extend_from_slice(b"+PONG\r\n"); return false; }
        _ => {}
    }
    if !*authed { resp_err(out, "NOAUTH Authentication required."); return false; }

    let ttl_arg = |text: &str, unit_ms: u64| text.parse::<u64>().ok().filter(|n| *n > 0).map(|n| Duration::from_millis(n.saturating_mul(unit_ms)));
    match name {
        "PING" | "ECHO" => if args.len() == 2 { resp_bulk(out, args[1]) } else { wrong_args(out) },
        "SELECT" => if args.get(1) == Some(&"0") { resp_ok(out) } else { resp_err(out, "ERR DB index is out of range") },
        // CONFIG GET/SET maxmemory and maxmemory-policy work as in Redis (not saved to the config file; use the admin panel for that)
        "CONFIG" if args.len() == 3 && args[1].eq_ignore_ascii_case("GET") && args[2].to_ascii_lowercase().starts_with("maxmemory") => {
            let (max, policy) = cache.eviction();
            let max = max.to_string();
            let known = [("maxmemory", max.as_str()), ("maxmemory-policy", policy.name())];
            let found: Vec<&str> = known.iter().filter(|(name, _)| glob_match(args[2].to_ascii_lowercase().as_bytes(), name.as_bytes())).flat_map(|(name, value)| [*name, *value]).collect();
            resp_array(out, found.into_iter());
        }
        "CONFIG" if args.len() == 4 && args[1].eq_ignore_ascii_case("SET") => {
            let (max, policy) = cache.eviction();
            let value = args[3].to_ascii_lowercase();
            // Sizes as in redis.conf: plain bytes or with a kb/mb/gb suffix
            let bytes = || [("gb", 1usize << 30), ("mb", 1 << 20), ("kb", 1 << 10), ("", 1)].iter()
                .find_map(|(suffix, unit)| value.strip_suffix(suffix).and_then(|n| n.parse::<usize>().ok()).and_then(|n| n.checked_mul(*unit)));
            match args[2].to_ascii_lowercase().as_str() {
                "maxmemory" => match bytes() { Some(bytes) => { cache.set_eviction(bytes, policy); resp_ok(out) } None => resp_err(out, "ERR argument must be a memory value") },
                "maxmemory-policy" => match EvictionPolicy::parse(&value) { Some(policy) => { cache.set_eviction(max, policy); resp_ok(out) } None => resp_err(out, "ERR argument must be one of the eviction policies") },
                _ => resp_err(out, "ERR Unknown option or number of arguments for CONFIG SET (TagCache supports maxmemory and maxmemory-policy)"),
            }
        }
        "CLIENT" | "CONFIG" if args.get(1).is_some_and(|sub| sub.eq_ignore_ascii_case("GET") || sub.eq_ignore_ascii_case("GETNAME")) => resp_nil(out),
        "CLIENT" => resp_ok(out),                              // SETNAME / SETINFO from client libraries
        "COMMAND" => out.extend_from_slice(b"*0\r\n"),         // redis-cli asks at startup
        "DBSIZE" => resp_int(out, cache.len() as i64),
        "INFO" => {
            let s = cache.get_stats();
            resp_bulk(out, &format!("# Server\r\nredis_version:7.0.0\r\nredis_mode:standalone\r\ntagcache_version:{}\r\n# Memory\r\nused_memory:{}\r\nmaxmemory:{}\r\nmaxmemory_policy:{}\r\n# Stats\r\nkeyspace_hits:{}\r\nkeyspace_misses:{}\r\nevicted_keys:{}\r\n# Cluster\r\ncluster_enabled:{}\r\n# Keyspace\r\ndb0:keys={},expires=0,avg_ttl=0\r\n",
                env!("CARGO_PKG_VERSION"), cache.used_memory(), cache.eviction().0, cache.eviction().1.name(), s.hits, s.misses, cache.evictions(), cache.cluster.get().is_some() as u8, cache.len()));
        }
        "GET" => if args.len() == 2 {
            if cache.get_with(args[1], |value| resp_bulk(out, value)).is_none() { resp_nil(out); }
        } else { wrong_args(out) },
        "STRLEN" => if args.len() == 2 { resp_int(out, cache.peek(args[1], |e| e.value.len() as i64).unwrap_or(0)) } else { wrong_args(out) },
        "TYPE" => if args.len() == 2 { let _ = write!(out, "+{}\r\n", if cache.peek(args[1], |_| ()).is_some() { "string" } else { "none" }); } else { wrong_args(out) },
        "MGET" => if args.len() >= 2 {
            let _ = write!(out, "*{}\r\n", args.len() - 1);
            for key in &args[1..] { if cache.get_with(key, |value| resp_bulk(out, value)).is_none() { resp_nil(out); } }
        } else { wrong_args(out) },
        // SET key value [EX seconds | PX milliseconds] [NX | XX]
        "SET" => if args.len() >= 3 {
            let (mut ttl, mut must_exist, mut i) = (None, None, 3);
            while i < args.len() {
                match args[i].to_ascii_uppercase().as_str() {
                    "NX" => must_exist = Some(false),
                    "XX" => must_exist = Some(true),
                    unit @ ("EX" | "PX") => {
                        i += 1;
                        ttl = args.get(i).and_then(|n| ttl_arg(n, if unit == "EX" { 1000 } else { 1 }));
                        if ttl.is_none() { resp_err(out, "ERR invalid expire time in 'set' command"); return false; }
                    }
                    _ => { resp_err(out, "ERR syntax error (supported SET options: EX, PX, NX, XX)"); return false; }
                }
                i += 1;
            }
            match cache.set_when(Key::new(args[1]), args[2].to_string(), Vec::new(), ttl, must_exist) {
                Ok(true) => resp_ok(out),
                Ok(false) => resp_nil(out),
                Err(e) => cache_err(out, e),
            }
        } else { wrong_args(out) },
        "SETNX" => if args.len() == 3 {
            match cache.add(Key::new(args[1]), args[2].to_string(), Vec::new(), None) { Ok(added) => resp_int(out, added as i64), Err(e) => cache_err(out, e) }
        } else { wrong_args(out) },
        // SETEX key seconds value / PSETEX key milliseconds value
        "SETEX" | "PSETEX" => if args.len() == 4 {
            match ttl_arg(args[2], if name == "SETEX" { 1000 } else { 1 }) {
                Some(ttl) => match cache.put(Key::new(args[1]), args[3].to_string(), Vec::new(), Some(ttl)) { Ok(()) => resp_ok(out), Err(e) => cache_err(out, e) },
                None => resp_err(out, &format!("ERR invalid expire time in '{}' command", name.to_ascii_lowercase())),
            }
        } else { wrong_args(out) },
        "MSET" => if args.len() >= 3 && args.len() % 2 == 1 {
            match args[1..].chunks(2).try_for_each(|pair| cache.put(Key::new(pair[0]), pair[1].to_string(), Vec::new(), None)) {
                Ok(()) => resp_ok(out),
                Err(e) => cache_err(out, e),
            }
        } else { wrong_args(out) },
        "GETDEL" => if args.len() == 2 {
            match cache.take(args[1]) { Some(value) => resp_bulk(out, &value), None => resp_nil(out) }
        } else { wrong_args(out) },
        "DEL" | "UNLINK" => if args.len() >= 2 {
            resp_int(out, args[1..].iter().filter(|k| cache.take(k).is_some()).count() as i64)
        } else { wrong_args(out) },
        "EXISTS" => if args.len() >= 2 {
            resp_int(out, args[1..].iter().filter(|k| cache.peek(k, |_| ()).is_some()).count() as i64)
        } else { wrong_args(out) },
        // Counters keep their remaining TTL, exactly like Redis
        "INCR" | "DECR" | "INCRBY" | "DECRBY" => {
            let by = match (name, args.len()) {
                ("INCR", 2) | ("DECR", 2) => Some(1),
                ("INCRBY", 3) | ("DECRBY", 3) => args[2].parse::<i64>().ok(),
                _ => { wrong_args(out); return false; }
            };
            let by = by.and_then(|by| if name.starts_with("DECR") { by.checked_neg() } else { Some(by) });
            match by.ok_or(String::new()).and_then(|by| cache.increment_with(Key::new(args[1]), by, Vec::new(), None, false)) {
                Ok(value) => resp_int(out, value),
                Err(e) if e.contains('_') => cache_err(out, &e), // limit codes such as key_too_long
                Err(_) => resp_err(out, not_int),
            }
        }
        // EXPIRE key seconds / PEXPIRE key milliseconds (zero or negative deletes the key)
        "EXPIRE" | "PEXPIRE" => if args.len() == 3 {
            match args[2].parse::<i64>() {
                Ok(n) if n <= 0 => resp_int(out, cache.take(args[1]).is_some() as i64),
                Ok(n) => resp_int(out, cache.expire(args[1], Some(Duration::from_millis((n as u64).saturating_mul(if name == "EXPIRE" { 1000 } else { 1 })))) as i64),
                Err(_) => resp_err(out, not_int),
            }
        } else { wrong_args(out) },
        "PERSIST" => if args.len() == 2 {
            let had_ttl = cache.peek(args[1], |e| e.ttl.is_some()).unwrap_or(false);
            resp_int(out, (had_ttl && cache.expire(args[1], None)) as i64)
        } else { wrong_args(out) },
        // -2 = no such key, -1 = no expiry
        "TTL" | "PTTL" => if args.len() == 2 {
            resp_int(out, match cache.peek(args[1], |e| e.remaining_ttl_ms()) {
                None => -2,
                Some(None) => -1,
                Some(Some(ms)) => if name == "TTL" { ms.div_ceil(1000) as i64 } else { ms as i64 },
            })
        } else { wrong_args(out) },
        "KEYS" => if args.len() == 2 {
            let keys = keys_matching(cache, args[1]);
            resp_array(out, keys.iter().map(String::as_str));
        } else { wrong_args(out) },
        // SCAN cursor [MATCH pattern] [COUNT n]: everything is returned in one page (cursor 0)
        "SCAN" => if args.len() >= 2 {
            let pattern = args.iter().position(|a| a.eq_ignore_ascii_case("MATCH")).and_then(|pos| args.get(pos + 1)).copied().unwrap_or("*");
            let keys = if args[1] == "0" { keys_matching(cache, pattern) } else { Vec::new() };
            out.extend_from_slice(b"*2\r\n");
            resp_bulk(out, "0");
            resp_array(out, keys.iter().map(String::as_str));
        } else { wrong_args(out) },
        "FLUSHDB" | "FLUSHALL" => { cache.flush_all(); resp_ok(out); }
        // TagCache extensions, so Redis clients can use tags:
        // TC.TAG key tag [tag ...]   -> 1 if the key exists and now carries exactly these tags
        "TC.TAG" => if args.len() >= 3 {
            match cache.set_tags(args[1], args[2..].iter().map(Tag::new).collect()) { Ok(found) => resp_int(out, found as i64), Err(e) => cache_err(out, e) }
        } else { wrong_args(out) },
        // TC.INVTAG tag [tag ...]    -> number of keys removed (keys with ANY of the tags)
        "TC.INVTAG" => if args.len() >= 2 {
            resp_int(out, cache.invalidate_tags_any(&args[1..].iter().map(Tag::new).collect::<Vec<_>>()) as i64)
        } else { wrong_args(out) },
        // TC.KEYS tag                -> keys carrying the tag
        "TC.KEYS" => if args.len() == 2 {
            let keys = cache.get_keys_by_tag(&Tag::new(args[1]));
            resp_array(out, keys.iter().map(Key::as_str));
        } else { wrong_args(out) },
        _ => resp_err(out, &format!("ERR unknown command '{}' (TagCache supports Redis string commands only)", args[0])),
    }
    false
}

// Read one command: a RESP array of bulk strings, or an inline (space separated) line.
// Ok(None) = clean EOF; Ok(Some(empty)) = blank line; Err = protocol violation or over the size limits.
async fn read_resp_command<R: AsyncBufRead + Unpin>(reader: &mut R, max_bulk: usize, line: &mut String) -> std::io::Result<Option<Vec<Vec<u8>>>> {
    const MAX_ARGS: usize = 1024 * 1024;
    let invalid = || std::io::Error::from(std::io::ErrorKind::InvalidData);
    let max_total = max_bulk.max(64 * 1024 * 1024); // bounds the memory one command can take
    line.clear();
    if (&mut *reader).take(max_bulk as u64).read_line(line).await? == 0 { return Ok(None); }
    if !line.ends_with('\n') { return Err(invalid()); }
    let header = line.trim_end();
    let Some(count) = header.strip_prefix('*') else {
        return Ok(Some(header.split_whitespace().map(|word| word.as_bytes().to_vec()).collect()));
    };
    let count: usize = count.parse().map_err(|_| invalid())?;
    if count > MAX_ARGS { return Err(invalid()); }
    let mut args = Vec::with_capacity(count.min(64));
    let mut total = 0usize;
    for _ in 0..count {
        line.clear();
        (&mut *reader).take(64).read_line(line).await?;
        let len: usize = line.trim_end().strip_prefix('$').and_then(|n| n.parse().ok()).ok_or_else(invalid)?;
        total = total.saturating_add(len);
        if len > max_bulk || total > max_total { return Err(invalid()); }
        let mut bulk = vec![0u8; len + 2]; // payload + CRLF
        reader.read_exact(&mut bulk).await?;
        bulk.truncate(len);
        args.push(bulk);
    }
    Ok(Some(args))
}

// Fast path: if `buf` already holds one complete RESP array command, return its arguments as slices
// of `buf` plus the number of bytes it occupies. None means "not all here yet, or unusual" and the
// caller falls back to read_resp_command, which also owns every error and size-limit reply.
fn parse_resp_buffered(buf: &[u8], max_bulk: usize) -> Option<(SmallVec<[&[u8]; 8]>, usize)> {
    // "<prefix><digits>\r\n" at `pos` -> (number, position after the line)
    fn number(buf: &[u8], pos: usize, prefix: u8) -> Option<(usize, usize)> {
        if *buf.get(pos)? != prefix { return None; }
        let (mut n, mut i) = (0usize, pos + 1);
        while let Some(d) = buf.get(i).filter(|b| b.is_ascii_digit()) {
            n = n.checked_mul(10)?.checked_add((d - b'0') as usize)?;
            i += 1;
        }
        (i > pos + 1 && buf.get(i) == Some(&b'\r') && buf.get(i + 1) == Some(&b'\n')).then_some((n, i + 2))
    }
    let (count, mut pos) = number(buf, 0, b'*')?;
    if count == 0 || count > 8 { return None; }
    let mut args = SmallVec::new();
    for _ in 0..count {
        let (len, start) = number(buf, pos, b'$')?;
        if len > max_bulk { return None; }
        let end = start.checked_add(len)?;
        if buf.get(end..end.checked_add(2)?)? != b"\r\n" { return None; }
        args.push(&buf[start..end]);
        pos = end + 2;
    }
    Some((args, pos))
}

async fn handle_resp_client(cache: Arc<Cache>, auth: Arc<AuthState>, mut stream: TcpStream) {
    const FLUSH_AT: usize = 64 * 1024;
    let max_bulk = cache.max_line_len();
    let (r, mut w) = stream.split();
    let mut reader = BufReader::with_capacity(16 * 1024, r);
    let mut line = String::new();
    let mut out: Vec<u8> = Vec::with_capacity(4096);
    let mut authed = !auth.require_auth;
    loop {
        let fast = match reader.fill_buf().await {
            Ok(buf) if buf.is_empty() => break, // client closed the connection
            Ok(buf) => parse_resp_buffered(buf, max_bulk).map(|(args, used)| (exec_resp_command(&cache, &auth, &mut authed, &args, &mut out), used)),
            Err(_) => break,
        };
        let close = if let Some((close, used)) = fast { reader.consume(used); close } else { match read_resp_command(&mut reader, max_bulk, &mut line).await {
            Ok(Some(args)) => !args.is_empty() && exec_resp_command(&cache, &auth, &mut authed, &args, &mut out),
            Ok(None) => break,
            Err(e) => {
                if e.kind() == std::io::ErrorKind::InvalidData { resp_err(&mut out, "ERR Protocol error"); }
                true
            }
        } };
        // Pipelined commands are answered with one write once the client's batch is consumed
        if !out.is_empty() && (close || out.len() >= FLUSH_AT || reader.buffer().is_empty()) {
            if w.write_all(&out).await.is_err() { break; }
            out.clear();
        }
        if close { break; }
    }
    let _ = w.shutdown().await;
}


// =============================
// CONFIG COMMAND HANDLERS
// =============================
async fn handle_config_command(config_command: ConfigCommands) -> anyhow::Result<()> {
    match config_command {
        ConfigCommands::Show { config } => {
            let config_path = config.map(PathBuf::from)
                .unwrap_or_else(|| TagCacheConfig::default_config_path());

            match TagCacheConfig::load_from_file(&config_path) {
                Ok(cfg) => {
                    println!("Configuration from: {}", config_path.display());
                    println!("{}", toml::to_string_pretty(&cfg)?);
                }
                Err(e) => {
                    println!("Error loading configuration: {}", e);
                    return Err(e);
                }
            }
            Ok(())
        }

        ConfigCommands::Set { key, value, config } => {
            let config_path = config.map(PathBuf::from)
                .unwrap_or_else(|| TagCacheConfig::default_config_path());

            // read_file (not load_from_file): environment overrides must not be written into the file
            let mut cfg = TagCacheConfig::read_file(&config_path)?;

            // Parse the key and update the config, refusing values the server would reject
            match set_config_value(&mut cfg, &key, &value).and_then(|_| cfg.validate()) {
                Ok(_) => {
                    cfg.save_to_file(&config_path)?;
                    println!("✓ Configuration updated: {} = {}", key, value);
                    println!("Configuration saved to: {}", config_path.display());
                    println!("Restart the server for changes to take effect.");
                }
                Err(e) => {
                    println!("Error setting configuration: {}", e);
                    return Err(e);
                }
            }
            Ok(())
        }

        ConfigCommands::Reset { config } => {
            let config_path = config.map(PathBuf::from)
                .unwrap_or_else(|| TagCacheConfig::default_config_path());

            let default_cfg = TagCacheConfig::default();
            default_cfg.save_to_file(&config_path)?;
            println!("✓ Configuration reset to defaults");
            println!("Configuration saved to: {}", config_path.display());
            println!("Restart the server for changes to take effect.");
            Ok(())
        }

        ConfigCommands::Path => {
            let config_path = TagCacheConfig::default_config_path();
            println!("Configuration file path: {}", config_path.display());
            if config_path.exists() {
                println!("Status: EXISTS");
            } else {
                println!("Status: NOT FOUND (will be created with defaults on first use)");
            }
            Ok(())
        }
    }
}

fn set_config_value(config: &mut TagCacheConfig, key: &str, value: &str) -> anyhow::Result<()> {
    let parts: Vec<&str> = key.split('.').collect();
    if parts.len() != 2 {
        anyhow::bail!("Invalid config key format. Use section.key (e.g., authentication.password)");
    }

    let section = parts[0];
    let field = parts[1];

    match section {
        "server" => match field {
            "http_port" => config.server.http_port = value.parse()?,
            "tcp_port" => config.server.tcp_port = value.parse()?,
            "redis_port" => config.server.redis_port = value.parse()?,
            "bind_address" => config.server.bind_address = value.parse()?,
            "num_shards" => config.server.num_shards = value.parse()?,
            "cleanup_interval_seconds" => config.server.cleanup_interval_seconds = value.parse()?,
            "allowed_origin" => config.server.allowed_origin = if value.is_empty() { None } else { Some(value.to_string()) },
            _ => anyhow::bail!("Unknown server field: {}", field),
        },
        "authentication" => match field {
            "username" => config.authentication.username = value.to_string(),
            "password" => config.authentication.password = value.to_string(),
            "token_lifetime_seconds" => config.authentication.token_lifetime_seconds = value.parse()?,
            _ => anyhow::bail!("Unknown authentication field: {}", field),
        },
        "cache" => match field {
            "default_ttl_seconds" => config.cache.default_ttl_seconds = value.parse()?,
            "max_tags_per_entry" => config.cache.max_tags_per_entry = value.parse()?,
            "max_key_length" => config.cache.max_key_length = value.parse()?,
            "max_value_length" => config.cache.max_value_length = value.parse()?,
            "max_memory_mb" => config.cache.max_memory_mb = value.parse()?,
            "eviction_policy" => config.cache.eviction_policy = value.to_string(),
            _ => anyhow::bail!("Unknown cache field: {}", field),
        },
        "cluster" => match field {
            "node" => config.cluster.node = value.to_string(),
            "secret" => config.cluster.secret = value.to_string(),
            _ => anyhow::bail!("Unknown cluster field: {} (edit the [[cluster.nodes]] list in the file itself)", field),
        },
        "logging" => match field {
            "level" => config.logging.level = value.to_string(),
            "format" => config.logging.format = value.to_string(),
            "file" => config.logging.file = if value.is_empty() { None } else { Some(value.to_string()) },
            _ => anyhow::bail!("Unknown logging field: {}", field),
        },
        "performance" => match field {
            "tcp_nodelay" => config.performance.tcp_nodelay = value.parse()?,
            "tcp_keepalive_seconds" => config.performance.tcp_keepalive_seconds = value.parse()?,
            "max_connections" => config.performance.max_connections = value.parse()?,
            _ => anyhow::bail!("Unknown performance field: {}", field),
        },
        "security" => match field {
            "require_auth" => config.security.require_auth = value.parse()?,
            "tcp_require_auth" => config.security.tcp_require_auth = value.parse()?,
            "rate_limit_per_minute" => config.security.rate_limit_per_minute = value.parse()?,
            "allowed_ips" => {
                if value.is_empty() {
                    config.security.allowed_ips = None;
                } else {
                    config.security.allowed_ips = Some(value.split(',').map(|s| s.trim().to_string()).collect());
                }
            },
            _ => anyhow::bail!("Unknown security field: {}", field),
        },
        _ => anyhow::bail!("Unknown config section: {}", section),
    }

    Ok(())
}
// =============================
// MAIN ENTRY POINT
// =============================
#[tokio::main] // Macro sets up a multi-threaded async runtime and runs this async fn as root task.
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Some(Commands::Server) | None => {
            // Start server mode (default behavior)
            start_server().await
        }
        Some(cmd) => {
            // Handle CLI commands
            let client = TagCacheClient::new(&cli.host, cli.port)
                .with_auth(cli.username, cli.password, cli.token);

            match cmd {
                Commands::Put { key, value, tags, ttl_ms } => {
                    client.put(&key, &value, tags.as_deref(), ttl_ms).await
                }
                Commands::Add { key, value, tags, ttl_ms } => {
                    client.add(&key, &value, tags.as_deref(), ttl_ms).await
                }
                Commands::Increment { key, by, tags, ttl_ms } => {
                    client.increment(&key, by, tags.as_deref(), ttl_ms).await
                }
                Commands::Decrement { key, by, tags, ttl_ms } => {
                    client.decrement(&key, by, tags.as_deref(), ttl_ms).await
                }
                Commands::Get { get_command } => {
                    match get_command {
                        GetCommands::Key { key } => client.get_key(&key).await,
                        GetCommands::Tag { tags } => client.get_keys_by_tag(&tags).await,
                    }
                }
                Commands::Flush { flush_command } => {
                    match flush_command {
                        FlushCommands::Key { key } => client.flush_key(&key).await,
                        FlushCommands::Tag { tags } => client.flush_tags(&tags).await,
                        FlushCommands::All => client.flush_all().await,
                    }
                }
                Commands::Stats => client.stats().await,
                Commands::Status => client.status().await,
                Commands::Health => client.health().await,
                Commands::Restart => client.restart().await,
                Commands::ChangePassword { new_password } => client.change_password(&new_password).await,
                Commands::ResetCredentials => client.reset_credentials().await,
                Commands::Config { config_command } => {
                    handle_config_command(config_command).await
                }
                Commands::Mcp { read_only } => run_mcp(&client, read_only).await,
                Commands::Server => unreachable!(), // Already handled above
            }
        }
    }
}

// =============================
// MCP SERVER (`tagcache mcp`)
// Model Context Protocol over stdio: one JSON-RPC message per line on stdin, replies on stdout.
// It is a client of a running TagCache server (the same --host/--port/credentials as the other CLI
// commands), so an AI agent can inspect and manage the cache. Nothing but protocol messages may be
// written to stdout; diagnostics go to stderr.
// =============================
const MCP_PROTOCOL_VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"]; // newest first

struct McpTool { name: &'static str, description: &'static str, writes: bool, destructive: bool, schema: fn() -> serde_json::Value }

fn mcp_tools() -> [McpTool; 7] {
    use serde_json::json;
    [
        McpTool { name: "cache_get", writes: false, destructive: false,
            description: "Read one key from TagCache: its value, tags, remaining lifetime in milliseconds (null = never expires) and creation time. Reports found=false when the key does not exist.",
            schema: || json!({"type": "object", "properties": {"key": {"type": "string", "description": "The exact key name"}}, "required": ["key"]}) },
        McpTool { name: "cache_search", writes: false, destructive: false,
            description: "List keys in TagCache with their tags and remaining lifetime (values are not included; use cache_get for a value). Filter by tags, by key prefix, or by a glob pattern. The first of tag_all, tag_any, prefix that is given decides the search; with no filter the newest keys are listed.",
            schema: || json!({"type": "object", "properties": {
                "tag_any": {"type": "array", "items": {"type": "string"}, "description": "Keys carrying at least one of these tags"},
                "tag_all": {"type": "array", "items": {"type": "string"}, "description": "Keys carrying every one of these tags"},
                "prefix": {"type": "string", "description": "Keys starting with this text, e.g. \"user:\""},
                "pattern": {"type": "string", "description": "Glob over key names with * and ?, e.g. \"user:*:profile\""},
                "limit": {"type": "integer", "minimum": 1, "maximum": 1000, "description": "Most keys to return (default 100)"}}}) },
        McpTool { name: "cache_stats", writes: false, destructive: false,
            description: "TagCache counters: hits, misses, hit ratio, number of keys and tags, memory used, the memory limit and eviction policy, and (when the server is part of a cluster) the state of every node.",
            schema: || json!({"type": "object", "properties": {}}) },
        McpTool { name: "cache_set", writes: true, destructive: false,
            description: "Store a text value under a key in TagCache, replacing any existing value. Tags group keys so they can be invalidated together later.",
            schema: || json!({"type": "object", "properties": {
                "key": {"type": "string", "description": "The key name"},
                "value": {"type": "string", "description": "The value to store (text; serialise objects to JSON first)"},
                "tags": {"type": "array", "items": {"type": "string"}, "description": "Tags to attach, e.g. [\"users\", \"tenant:7\"]"},
                "ttl_seconds": {"type": "number", "exclusiveMinimum": 0, "description": "Lifetime in seconds; omit to use the server default (normally: never expires)"}},
                "required": ["key", "value"]}) },
        McpTool { name: "cache_delete", writes: true, destructive: true,
            description: "Remove one key from TagCache. Reports whether the key existed.",
            schema: || json!({"type": "object", "properties": {"key": {"type": "string", "description": "The exact key name"}}, "required": ["key"]}) },
        McpTool { name: "cache_invalidate_tags", writes: true, destructive: true,
            description: "Remove every key that carries the given tags from TagCache and report how many were removed. mode \"any\" (default) removes keys with at least one of the tags; \"all\" removes only keys carrying every tag. Use cache_search first to see what would be removed.",
            schema: || json!({"type": "object", "properties": {
                "tags": {"type": "array", "items": {"type": "string"}, "minItems": 1, "description": "The tags to invalidate"},
                "mode": {"type": "string", "enum": ["any", "all"], "description": "\"any\" (default) or \"all\""}},
                "required": ["tags"]}) },
        McpTool { name: "cache_flush", writes: true, destructive: true,
            description: "Remove EVERY key from TagCache (the whole cluster, if clustered). Cannot be undone. Only use when the user has explicitly asked to empty the cache; confirm must be true.",
            schema: || json!({"type": "object", "properties": {"confirm": {"type": "boolean", "description": "Must be true"}}, "required": ["confirm"]}) },
    ]
}

impl TagCacheClient {
    // One authenticated JSON request; the reply body as JSON, or a message fit to show the model.
    async fn json_call(&self, method: reqwest::Method, path: &str, body: Option<serde_json::Value>) -> Result<serde_json::Value, String> {
        let mut request = self.client.request(method, format!("{}{}", self.base_url, path)).timeout(Duration::from_secs(10));
        if let Some(auth) = &self.auth_header { request = request.header("Authorization", auth); }
        if let Some(body) = body { request = request.json(&body); }
        let response = request.send().await.map_err(|e| format!("Cannot reach the TagCache server at {}: {}", self.base_url, e))?;
        let status = response.status();
        let text = response.text().await.map_err(|e| e.to_string())?;
        if status == reqwest::StatusCode::UNAUTHORIZED {
            return Err("TagCache rejected the credentials. Set TAGCACHE_USERNAME and TAGCACHE_PASSWORD (or TAGCACHE_TOKEN) for the MCP server.".into());
        }
        match serde_json::from_str::<serde_json::Value>(&text) {
            Ok(json) if status.is_success() && json.get("ok") != Some(&serde_json::Value::Bool(false)) => Ok(json),
            Ok(json) => Err(format!("TagCache refused the request: {}", json.get("error").and_then(|e| e.as_str()).unwrap_or(&text))),
            Err(_) => Err(format!("Unexpected reply from TagCache (HTTP {}): {}", status.as_u16(), text.chars().take(200).collect::<String>())),
        }
    }
}

// Percent-encode a key as one URL path segment.
fn path_segment(key: &str) -> String {
    key.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{:02X}", b) }).collect()
}

async fn mcp_call_tool(client: &TagCacheClient, name: &str, args: &serde_json::Value) -> Result<serde_json::Value, String> {
    use reqwest::Method;
    use serde_json::json;
    let text = |field: &str| args.get(field).and_then(|v| v.as_str()).filter(|v| !v.is_empty()).ok_or_else(|| format!("\"{}\" is required and must be a non-empty string", field));
    let list = |field: &str| -> Result<Option<Vec<&str>>, String> {
        match args.get(field) {
            None | Some(serde_json::Value::Null) => Ok(None),
            Some(value) => value.as_array().and_then(|items| items.iter().map(|i| i.as_str()).collect::<Option<Vec<_>>>())
                .map(Some).ok_or_else(|| format!("\"{}\" must be an array of strings", field)),
        }
    };
    match name {
        "cache_get" => {
            let key = text("key")?;
            let found = client.json_call(Method::GET, &format!("/keys/{}?raw=true", path_segment(key)), None).await?;
            Ok(if found.get("error").is_some() { json!({"found": false, "key": key}) } else { json!({"found": true, "key": found["key"], "value": found["value"], "tags": found["tags"], "ttl_ms": found["ttl_ms"], "created_ms": found["created_ms"]}) })
        }
        "cache_search" => {
            let mut body = serde_json::Map::new();
            for (argument, field) in [("tag_any", "tag_any"), ("tag_all", "tag_all")] {
                if let Some(tags) = list(argument)? { body.insert(field.into(), json!(tags)); }
            }
            for (argument, field) in [("prefix", "q"), ("pattern", "pattern")] {
                if let Some(value) = args.get(argument).and_then(|v| v.as_str()) { body.insert(field.into(), json!(value)); }
            }
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(100).clamp(1, 1000);
            body.insert("limit".into(), json!(limit));
            let found = client.json_call(Method::POST, "/search", Some(body.into())).await?;
            let keys = found["keys"].as_array().cloned().unwrap_or_default();
            // Say when the listing was cut off, so the model does not take it for the whole set
            Ok(json!({"count": keys.len(), "limit_reached": keys.len() as u64 >= limit, "keys": keys}))
        }
        "cache_stats" => {
            let mut stats = client.json_call(Method::GET, "/stats", None).await?;
            if let Some(object) = stats.as_object_mut() { object.remove("shard_items"); object.remove("shard_bytes"); } // noise for a model
            let cluster = client.json_call(Method::GET, "/cluster", None).await.ok().filter(|c| c["enabled"] == true);
            if let Some(cluster) = cluster { stats["cluster_nodes"] = cluster["nodes"].clone(); }
            Ok(stats)
        }
        "cache_set" => {
            let mut body = json!({"key": text("key")?, "value": args.get("value").and_then(|v| v.as_str()).ok_or("\"value\" is required and must be a string")?, "tags": list("tags")?.unwrap_or_default()});
            if let Some(ttl) = args.get("ttl_seconds").filter(|v| !v.is_null()) {
                let seconds = ttl.as_f64().filter(|s| *s > 0.0 && s.is_finite()).ok_or("\"ttl_seconds\" must be a number greater than 0")?;
                body["ttl_ms"] = json!(((seconds * 1000.0).ceil() as u64).max(1));
            }
            let stored = client.json_call(Method::POST, "/put", Some(body)).await?;
            Ok(json!({"stored": true, "ttl_ms": stored["ttl_ms"]}))
        }
        "cache_delete" => {
            let removed = client.json_call(Method::POST, "/invalidate-key", Some(json!({"key": text("key")?}))).await?;
            Ok(json!({"deleted": removed["success"]}))
        }
        "cache_invalidate_tags" => {
            let tags = list("tags")?.filter(|tags| !tags.is_empty()).ok_or("\"tags\" is required and must be a non-empty array of strings")?;
            let mode = args.get("mode").and_then(|v| v.as_str()).unwrap_or("any");
            let removed = client.json_call(Method::POST, "/invalidate/tags", Some(json!({"tags": tags, "mode": mode}))).await?;
            let mut result = json!({"removed": removed["count"]});
            if let Some(unreachable) = removed.get("unreachable") { result["unreachable_nodes"] = unreachable.clone(); }
            Ok(result)
        }
        "cache_flush" => {
            if args.get("confirm") != Some(&json!(true)) { return Err("Refusing to empty the cache: pass confirm=true, and only when the user explicitly asked for it.".into()); }
            let removed = client.json_call(Method::POST, "/flush", None).await?;
            Ok(json!({"removed": removed["count"]}))
        }
        _ => Err(format!("Unknown tool: {}", name)),
    }
}

// Answer one JSON-RPC message. None for notifications, which get no reply.
async fn mcp_handle(client: &TagCacheClient, read_only: bool, message: &serde_json::Value) -> Option<serde_json::Value> {
    use serde_json::json;
    let id = message.get("id").filter(|id| !id.is_null())?.clone(); // no id = notification
    let reply = |result: serde_json::Value| Some(json!({"jsonrpc": "2.0", "id": id, "result": result}));
    let error = |code: i64, text: String| Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": text}}));
    let offered = || mcp_tools().into_iter().filter(|tool| !(read_only && tool.writes));
    match message.get("method").and_then(|m| m.as_str()).unwrap_or("") {
        "initialize" => {
            // Speak the client's version when we know it, otherwise offer our newest
            let asked = message["params"]["protocolVersion"].as_str().unwrap_or("");
            let version = MCP_PROTOCOL_VERSIONS.iter().find(|v| **v == asked).unwrap_or(&MCP_PROTOCOL_VERSIONS[0]);
            reply(json!({
                "protocolVersion": version,
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "tagcache", "title": "TagCache", "version": env!("CARGO_PKG_VERSION")},
                "instructions": "Tools for a TagCache server: an in-memory key-value cache where every key can carry tags, and all keys with a tag can be invalidated at once. Values are text. Prefer cache_search (by tag or key prefix) to find keys, then cache_get for a value. cache_delete, cache_invalidate_tags and cache_flush remove data from a live cache: use them only for what the user asked.",
            }))
        }
        "ping" => reply(json!({})),
        "tools/list" => reply(json!({"tools": offered().map(|tool| json!({
            "name": tool.name, "description": tool.description, "inputSchema": (tool.schema)(),
            "annotations": {"readOnlyHint": !tool.writes, "destructiveHint": tool.destructive, "idempotentHint": true, "openWorldHint": false},
        })).collect::<Vec<_>>()})),
        "tools/call" => {
            let name = message["params"]["name"].as_str().unwrap_or("");
            if !offered().any(|tool| tool.name == name) { return error(-32602, format!("Unknown tool: {}", name)); }
            let no_arguments = json!({});
            let arguments = message["params"].get("arguments").filter(|a| a.is_object()).unwrap_or(&no_arguments);
            // A failed tool is a result the model can read and react to, not a protocol error
            match mcp_call_tool(client, name, arguments).await {
                Ok(result) => reply(json!({"content": [{"type": "text", "text": result.to_string()}], "structuredContent": result, "isError": false})),
                Err(text) => reply(json!({"content": [{"type": "text", "text": text}], "isError": true})),
            }
        }
        method => error(-32601, format!("Method not found: {}", method)),
    }
}

async fn run_mcp(client: &TagCacheClient, read_only: bool) -> anyhow::Result<()> {
    use std::io::{BufRead, Write};
    eprintln!("tagcache mcp: serving {} on stdio{}", client.base_url, if read_only { " (read-only)" } else { "" });
    let mut line = String::new();
    loop {
        line.clear();
        // Requests are handled one at a time, so a blocking read between them is all that is needed
        if tokio::task::block_in_place(|| std::io::stdin().lock().read_line(&mut line))? == 0 { return Ok(()); } // client closed stdin
        if line.trim().is_empty() { continue; }
        let reply = match serde_json::from_str::<serde_json::Value>(&line) {
            Ok(message) => mcp_handle(client, read_only, &message).await,
            Err(e) => Some(serde_json::json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": format!("Parse error: {}", e)}})),
        };
        if let Some(reply) = reply {
            let mut stdout = std::io::stdout().lock();
            writeln!(stdout, "{}", reply)?;
            stdout.flush()?;
        }
    }
}

// =============================
// SERVER IMPLEMENTATION
// =============================
// Logging: RUST_LOG wins when set, otherwise [logging] level. Output goes to stdout or [logging] file.
fn init_logging(logging: &LoggingConfig) -> anyhow::Result<()> {
    use tracing_subscriber::{fmt::writer::BoxMakeWriter, EnvFilter};
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(&logging.level));
    let writer = match &logging.file {
        Some(path) => {
            let file = fs::OpenOptions::new().create(true).append(true).open(path)
                .map_err(|e| anyhow::anyhow!("cannot open log file {}: {}", path, e))?;
            BoxMakeWriter::new(std::sync::Mutex::new(file))
        }
        None => BoxMakeWriter::new(std::io::stdout),
    };
    let builder = tracing_subscriber::fmt().with_env_filter(filter).with_writer(writer).with_ansi(logging.file.is_none());
    if logging.format == "json" { builder.json().init() } else { builder.init() }
    Ok(())
}

// Resolves on Ctrl+C or SIGTERM so `docker stop` / `systemctl stop` shut down promptly.
async fn shutdown_signal() {
    let ctrl_c = async { let _ = tokio::signal::ctrl_c().await; };
    #[cfg(unix)]
    {
        let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("install SIGTERM handler");
        tokio::select! { _ = ctrl_c => {}, _ = terminate.recv() => {} }
    }
    #[cfg(not(unix))]
    ctrl_c.await;
}

async fn start_server() -> anyhow::Result<()> {
    // Load configuration from file (+ environment overrides)
    let config_path = TagCacheConfig::default_config_path();
    let config = TagCacheConfig::load_from_file(&config_path)?;

    init_logging(&config.logging)?;

    println!("TagCache Server starting...");
    println!("Configuration loaded from: {}", config_path.display());
    if config.security.require_auth && config.authentication.username == "admin" && config.authentication.password == "password" {
        warn!("Running with the default credentials admin/password. Change them before exposing this server.");
    }

    // Build the cache (Arc so it can be shared across tasks / threads).
    let cache = Arc::new(Cache::with_config(config.server.num_shards, config.cache.clone()));

    // Use credentials from configuration file
    let auth_creds = Credentials {
        username: config.authentication.username.clone(),
        password: config.authentication.password.clone(),
    };
    let auth_state = Arc::new(AuthState::new(auth_creds, &config, config_path.clone()));

    // Initialize system monitor for CPU stats
    let mut system = System::new_all();
    system.refresh_all(); // Initial refresh
    let system_monitor = Arc::new(parking_lot::Mutex::new(system));

    // JSON escaping can double a value's size on the wire.
    let max_body_bytes = config.cache.max_value_length.saturating_mul(2).saturating_add(1024 * 1024);
    let cluster = Cluster::new(&config.cluster, max_body_bytes)?;
    if let Some(cluster) = &cluster {
        let _ = cache.cluster.set(cluster.clone());
        let (first, last) = cluster.slot_range(cluster.me);
        info!("Cluster node '{}' ({} of {}), hash slots {}-{}", config.cluster.node, cluster.me + 1, cluster.nodes.len(), first, last);
    }

    let app_state = Arc::new(AppState {
        cache: cache.clone(),
        auth: auth_state.clone(),
        system: system_monitor,
        cluster,
    });

    // Background task: periodically sweep expired entries and login tokens to free memory.
    let cleanup_cache = cache.clone();
    let cleanup_auth = auth_state.clone();
    let cleanup_interval = config.cleanup_interval();
    tokio::spawn(async move { // Spawn detached task (no join handle needed here)
        let mut interval = time::interval(cleanup_interval);
        loop {
            interval.tick().await;                       // Wait for next tick
            let expired_count = cleanup_cache.cleanup_expired();
            if expired_count > 0 {                       // Only log if we did work
                info!("Cleaned up {} expired entries", expired_count);
            }
            cleanup_auth.purge_expired_tokens();
        }
    });

    // Launch TCP server early (independent of HTTP lifecycle). Errors logged to stderr.
    let tcp_cache = cache.clone();
    let perf_config = config.performance.clone();
    let tcp_port = config.server.tcp_port;
    let tcp_auth_state = auth_state.clone();
    let bind = config.server.bind_address;
    tokio::spawn(async move {
        if let Err(e) = serve_tcp("TagCache TCP", bind, tcp_port, perf_config, move |sock| handle_tcp_client(tcp_cache.clone(), tcp_auth_state.clone(), sock)).await { eprintln!("TCP server error: {e}"); }
    });

    // Redis-compatible listener (optional). A busy port (e.g. a local Redis) is not fatal.
    if config.server.redis_port != 0 {
        let (redis_cache, redis_auth, perf_config, redis_port) = (cache.clone(), auth_state.clone(), config.performance.clone(), config.server.redis_port);
        tokio::spawn(async move {
            if let Err(e) = serve_tcp("Redis-compatible", bind, redis_port, perf_config, move |sock| handle_resp_client(redis_cache.clone(), redis_auth.clone(), sock)).await {
                warn!("Redis-compatible port {} is not available ({}). Set server.redis_port to another port, or 0 to disable.", redis_port, e);
            }
        });
    }

    // Build Axum router with all endpoints.
    let app = build_app(app_state.clone(), config.server.allowed_origin.clone(), max_body_bytes)?;

    // Bind TCP listener for HTTP (await returns listener only when bind succeeds).
    use axum::serve::ListenerExt;
    let nodelay = config.performance.tcp_nodelay;
    let listener = tokio::net::TcpListener::bind((bind, config.server.http_port)).await?
        .tap_io(move |tcp| { let _ = tcp.set_nodelay(nodelay); });
    info!("TagCache listening on {} HTTP port={} TCP port={} Redis port={} shards={} cleanup={:?}",
          bind, config.server.http_port, config.server.tcp_port, config.server.redis_port, config.server.num_shards, cleanup_interval);
    if !bind.is_loopback() && !config.security.tcp_require_auth {
        warn!("The TagCache TCP port {} has no authentication and is reachable from other machines. Set security.tcp_require_auth = true, firewall it, or set server.bind_address = \"127.0.0.1\".", config.server.tcp_port);
    }

    // Serve HTTP until Ctrl+C / SIGTERM.
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(()) // Return Result success
}

// =============================
// TESTS (cargo test)
// =============================
#[cfg(test)]
mod tests {
    use super::*;

    fn tags(names: &[&str]) -> Vec<Tag> { names.iter().map(Tag::new).collect() }

    fn tcp(cache: &Cache, line: &str) -> String {
        let mut out = Vec::new();
        exec_tcp_command(cache, line, &mut out);
        String::from_utf8(out).unwrap()
    }

    // The tag index must mirror the entries exactly: every (key, tag) pair indexed, nothing else.
    fn assert_index_consistent(cache: &Cache) {
        for shard in &cache.shards {
            let mut pairs = 0;
            for entry in shard.entries.iter() {
                for tag in &entry.tags {
                    assert!(shard.tag_to_keys.get(tag).is_some_and(|keys| keys.contains(entry.key())), "{:?} missing from index of {:?}", entry.key(), tag);
                }
                pairs += entry.tags.iter().collect::<HashSet<_>>().len();
            }
            assert_eq!(shard.tag_to_keys.iter().map(|t| t.len()).sum::<usize>(), pairs, "stale keys left in tag index");
            assert!(shard.tag_to_keys.iter().all(|t| !t.is_empty()), "empty tag left in index");
            assert_eq!(shard.bytes.load(Relaxed), shard.entries.iter().map(|e| Shard::weight(e.key(), e.value())).sum::<usize>(), "byte counter drifted");
        }
    }

    #[test]
    fn put_get_and_retag() {
        let cache = Cache::new(4);
        cache.put(Key::new("k"), "v1".into(), tags(&["a", "b"]), None).unwrap();
        assert_eq!(cache.get(&Key::new("k")).as_deref(), Some("v1"));
        // Re-put with different tags: the old tag must stop matching
        cache.put(Key::new("k"), "v2".into(), tags(&["b", "c"]), None).unwrap();
        assert!(cache.get_keys_by_tag(&Tag::new("a")).is_empty());
        assert_eq!(cache.invalidate_tag(&Tag::new("a")), 0);
        assert_eq!(cache.get(&Key::new("k")).as_deref(), Some("v2"));
        assert_index_consistent(&cache);
        assert_eq!(cache.invalidate_tag(&Tag::new("c")), 1);
        assert_eq!(cache.get(&Key::new("k")), None);
        assert_index_consistent(&cache);
    }

    // Regression: invalidating by one tag used to leave the key in its other tags' sets, so a
    // later re-put could be listed (and deleted) under a tag it no longer had.
    #[test]
    fn invalidate_tag_unlinks_other_tags() {
        let cache = Cache::new(4);
        cache.put(Key::new("k"), "v".into(), tags(&["a", "b"]), None).unwrap();
        assert_eq!(cache.invalidate_tag(&Tag::new("a")), 1);
        cache.put(Key::new("k"), "v".into(), tags(&["c"]), None).unwrap();
        assert!(cache.get_keys_by_tag(&Tag::new("b")).is_empty());
        assert_eq!(cache.invalidate_tag(&Tag::new("b")), 0);
        assert_eq!(cache.get(&Key::new("k")).as_deref(), Some("v"));
        assert_index_consistent(&cache);
    }

    #[test]
    fn add_incr_decr() {
        let cache = Cache::new(4);
        assert!(cache.add(Key::new("n"), "5".into(), vec![], None).unwrap());
        assert!(!cache.add(Key::new("n"), "9".into(), vec![], None).unwrap());
        assert_eq!(cache.increment(Key::new("n"), 3, vec![], None), Ok(8));
        assert_eq!(cache.decrement(Key::new("n"), 10, tags(&["t"]), None), Ok(-2));
        assert_eq!(cache.get_keys_by_tag(&Tag::new("t")).len(), 1);
        assert_eq!(cache.increment(Key::new("fresh"), 7, vec![], None), Ok(7));
        cache.put(Key::new("s"), "abc".into(), vec![], None).unwrap();
        assert!(cache.increment(Key::new("s"), 1, vec![], None).is_err());
        cache.put(Key::new("max"), i64::MAX.to_string(), vec![], None).unwrap();
        assert_eq!(cache.increment(Key::new("max"), 1, vec![], None), Err("integer overflow".to_string()));
        assert_eq!(cache.decrement(Key::new("n"), i64::MIN, vec![], None), Err("integer overflow".to_string()));
        assert_index_consistent(&cache);
    }

    #[test]
    fn ttl_expiry_cleans_index() {
        let cache = Cache::new(2);
        cache.put(Key::new("gone"), "v".into(), tags(&["t"]), Some(Duration::from_millis(1))).unwrap();
        cache.put(Key::new("swept"), "v".into(), tags(&["t"]), Some(Duration::from_millis(1))).unwrap();
        cache.put(Key::new("stays"), "v".into(), tags(&["t"]), None).unwrap();
        std::thread::sleep(Duration::from_millis(15));
        assert_eq!(cache.get(&Key::new("gone")), None);   // lazy removal on read
        assert!(cache.add(Key::new("gone"), "new".into(), vec![], None).unwrap()); // expired counts as absent
        assert_eq!(cache.cleanup_expired(), 1);           // sweeper removes the other one
        assert_eq!(cache.get_keys_by_tag(&Tag::new("t")).len(), 1);
        assert_index_consistent(&cache);
    }

    #[test]
    fn limits_and_default_ttl() {
        let limits = CacheConfig { default_ttl_seconds: 60, max_tags_per_entry: 1, max_key_length: 4, max_value_length: 8, ..Default::default() };
        let cache = Cache::with_config(2, limits);
        assert_eq!(cache.put(Key::new("toolong"), "v".into(), vec![], None), Err("key_too_long"));
        assert_eq!(cache.put(Key::new("k"), "123456789".into(), vec![], None), Err("value_too_large"));
        assert_eq!(cache.put(Key::new("k"), "v".into(), tags(&["a", "b"]), None), Err("too_many_tags"));
        cache.put(Key::new("k"), "v".into(), vec![], None).unwrap();
        assert!(cache.peek("k", |e| e.ttl) == Some(Some(Duration::from_secs(60))));
        cache.put(Key::new("k2"), "v".into(), vec![], Some(Duration::from_secs(5))).unwrap();
        assert!(cache.peek("k2", |e| e.ttl) == Some(Some(Duration::from_secs(5))));
    }

    #[test]
    fn invalidate_any_all_and_flush() {
        let cache = Cache::new(8);
        cache.put(Key::new("ab"), "v".into(), tags(&["a", "b"]), None).unwrap();
        cache.put(Key::new("a"), "v".into(), tags(&["a"]), None).unwrap();
        cache.put(Key::new("b"), "v".into(), tags(&["b"]), None).unwrap();
        assert_eq!(cache.invalidate_tags_all(&tags(&["a", "b"])), 1);
        assert_eq!(cache.invalidate_tags_any(&tags(&["a", "b"])), 2);
        cache.put(Key::new("x"), "v".into(), tags(&["a"]), None).unwrap();
        assert_eq!(cache.flush_all(), 1);
        assert_index_consistent(&cache);
        let stats = cache.get_stats();
        assert_eq!((stats.puts, stats.invalidations), (4, 4));
    }

    #[test]
    fn tcp_protocol_wire_format() {
        let cache = Cache::new(4);
        assert_eq!(tcp(&cache, "PUT\tuser:1\t60000\tusers,trial\thello\tworld"), "OK");
        assert_eq!(tcp(&cache, "get\tuser:1"), "VALUE\thello\tworld");
        assert_eq!(tcp(&cache, "GET\tnope"), "NF");
        assert_eq!(tcp(&cache, "ADD\tc\t-\t-\t100"), "ADDED");
        assert_eq!(tcp(&cache, "ADD\tc\t-\t-\t200"), "EXISTS");
        assert_eq!(tcp(&cache, "INCR\tc"), "VALUE\t101");
        assert_eq!(tcp(&cache, "DECR\tc\t11\t-\tusers"), "VALUE\t90");
        assert_eq!(tcp(&cache, "INCR\tuser:1"), "ERR value is not an integer");
        assert_eq!(tcp(&cache, "INCR\tc\tabc"), "ERR invalid_amount");
        assert_eq!(tcp(&cache, "PUT\tk\tsoon\t-\tv"), "ERR invalid_ttl");
        assert_eq!(tcp(&cache, "PUT"), "ERR missing_key");
        let mut keys: Vec<String> = tcp(&cache, "KEYS_BY_TAG\tusers").strip_prefix("KEYS\t").unwrap().split(',').map(String::from).collect();
        keys.sort();
        assert_eq!(keys, ["c", "user:1"]);
        assert_eq!(tcp(&cache, "INV_TAGS_ALL\tusers,trial"), "INV_TAGS_ALL\t1");
        assert_eq!(tcp(&cache, "INV_TAGS_ANY\tusers, trial"), "INV_TAGS_ANY\t1");
        assert_eq!(tcp(&cache, "PUT\ta\t-\t-\t1"), "OK");
        assert_eq!(tcp(&cache, "INV_KEYS\ta,missing"), "INV_KEYS\t1");
        assert_eq!(tcp(&cache, "DEL\ta"), "DEL nf");
        assert_eq!(tcp(&cache, "INV_TAG\tusers"), "INV_TAG\t0");
        assert!(tcp(&cache, "STATS").starts_with("STATS\t"));
        assert_eq!(tcp(&cache, "FLUSH"), "FLUSH\t0");
        assert_eq!(tcp(&cache, "BOGUS"), "ERR unknown_command");
    }

    #[test]
    fn redis_protocol_commands() {
        let cache = Cache::new(4);
        let config = TagCacheConfig::default();
        let auth = AuthState::new(Credentials { username: "admin".into(), password: "secret".into() }, &config, PathBuf::new());
        let mut authed = false;
        let mut redis = |command: &[&str]| {
            let args: Vec<Vec<u8>> = command.iter().map(|a| a.as_bytes().to_vec()).collect();
            let mut out = Vec::new();
            exec_resp_command(&cache, &auth, &mut authed, &args, &mut out);
            String::from_utf8(out).unwrap()
        };
        assert_eq!(redis(&["PING"]), "+PONG\r\n");
        assert_eq!(redis(&["GET", "k"]), "-NOAUTH Authentication required.\r\n");
        assert!(redis(&["AUTH", "wrong"]).starts_with("-WRONGPASS"));
        assert!(redis(&["HELLO", "3"]).starts_with("-NOPROTO"));
        assert_eq!(redis(&["AUTH", "admin", "secret"]), "+OK\r\n");
        assert_eq!(redis(&["set", "k", "hello"]), "+OK\r\n");
        assert_eq!(redis(&["GET", "k"]), "$5\r\nhello\r\n");
        assert_eq!(redis(&["GET", "missing"]), "$-1\r\n");
        assert_eq!(redis(&["SET", "k", "other", "NX"]), "$-1\r\n");
        assert_eq!(redis(&["SET", "new", "v", "XX"]), "$-1\r\n");
        assert_eq!(redis(&["SET", "k", "v2", "XX", "EX", "100"]), "+OK\r\n");
        assert_eq!(redis(&["TTL", "k"]), ":100\r\n");
        assert_eq!(redis(&["PERSIST", "k"]), ":1\r\n");
        assert_eq!(redis(&["TTL", "k"]), ":-1\r\n");
        assert_eq!(redis(&["TTL", "missing"]), ":-2\r\n");
        assert_eq!(redis(&["SETEX", "n", "50", "10"]), "+OK\r\n");
        assert_eq!(redis(&["INCRBY", "n", "5"]), ":15\r\n");
        assert_eq!(redis(&["DECR", "n"]), ":14\r\n");
        assert_eq!(redis(&["TTL", "n"]), ":50\r\n"); // counters keep their TTL
        assert_eq!(redis(&["INCR", "k"]), "-ERR value is not an integer or out of range\r\n");
        assert_eq!(redis(&["EXPIRE", "k", "10"]), ":1\r\n");
        assert_eq!(redis(&["MSET", "a", "1", "b", "2"]), "+OK\r\n");
        assert_eq!(redis(&["MGET", "a", "nope", "b"]), "*3\r\n$1\r\n1\r\n$-1\r\n$1\r\n2\r\n");
        assert_eq!(redis(&["EXISTS", "a", "b", "nope"]), ":2\r\n");
        assert_eq!(redis(&["KEYS", "?"]), redis(&["SCAN", "0", "MATCH", "?"]).replacen("*2\r\n$1\r\n0\r\n", "", 1));
        assert_eq!(redis(&["TC.TAG", "a", "letters"]), ":1\r\n");
        assert_eq!(redis(&["TC.KEYS", "letters"]), "*1\r\n$1\r\na\r\n");
        assert_eq!(redis(&["TC.INVTAG", "letters"]), ":1\r\n");
        assert_eq!(redis(&["GETDEL", "b"]), "$1\r\n2\r\n");
        assert_eq!(redis(&["DEL", "a", "b", "k"]), ":1\r\n");
        assert_eq!(redis(&["DBSIZE"]), ":1\r\n");
        assert!(redis(&["LPUSH", "list", "x"]).starts_with("-ERR unknown command"));
        assert_eq!(redis(&["FLUSHALL"]), "+OK\r\n");
        assert!(glob_match(b"user:*:name", b"user:42:name") && !glob_match(b"user:?", b"user:42"));
        for (pattern, text, expected) in [("", "", true), ("*", "", true), ("*", "abc", true), ("a*", "a", true), ("*c", "abc", true),
            ("a*c", "abxc", true), ("a*c", "abxd", false), ("a?c", "abc", true), ("a?c", "ac", false), ("?", "", false),
            ("a\\*c", "a*c", true), ("a\\*c", "abc", false), ("a\\", "a\\", true), ("*a*b", "xaxxb", true), ("*a*b", "xbxxa", false),
            ("a**b", "ab", true), ("abc", "ab", false), ("ab", "abc", false), ("*\\?", "what?", true)] {
            assert_eq!(glob_match(pattern.as_bytes(), text.as_bytes()), expected, "{pattern:?} against {text:?}");
        }
        // A pattern that made the old recursive matcher take exponential time must finish at once
        let started = Instant::now();
        assert!(!glob_match(format!("{}b", "a*".repeat(40)).as_bytes(), "a".repeat(5000).as_bytes()));
        assert!(started.elapsed() < Duration::from_secs(2), "glob matching is too slow: {:?}", started.elapsed());
    }

    #[test]
    fn resp_fast_path_parses_only_complete_commands() {
        let two = b"*2\r\n$3\r\nGET\r\n$1\r\nk\r\n*3\r\n$3\r\nSET\r\n$1\r\nk\r\n$0\r\n\r\n";
        let (args, used) = parse_resp_buffered(two, 1024).unwrap();
        assert_eq!((&args[..], used), (&[&b"GET"[..], b"k"][..], 20));
        let (args, used2) = parse_resp_buffered(&two[used..], 1024).unwrap();
        assert_eq!((&args[..], used + used2), (&[&b"SET"[..], b"k", b""][..], two.len()));
        // Anything short of a whole command, inline commands, oversized or malformed input: slow path
        for cut in 0..20 { assert!(parse_resp_buffered(&two[..cut], 1024).is_none(), "cut at {cut}"); }
        assert!(parse_resp_buffered(b"PING\r\n", 1024).is_none());
        assert!(parse_resp_buffered(b"*1\r\n$4\r\nPINGxx", 1024).is_none());
        assert!(parse_resp_buffered(b"*1\r\n$4\r\nPING\r\n", 3).is_none());
        assert!(parse_resp_buffered(b"*1\r\n$99999999999999999999999\r\n", 1024).is_none());
        // Counters still add up across threads
        let c = StripedCounter::default();
        std::thread::scope(|s| for _ in 0..4 { s.spawn(|| for _ in 0..1000 { c.incr() }); });
        assert_eq!(c.sum(), 4000);
    }

    #[test]
    fn eviction_keeps_the_cache_under_its_memory_limit() {
        let value = "x".repeat(100);
        let per_key = 100 + ENTRY_OVERHEAD;
        let put = |cache: &Cache, key: String, ttl: Option<Duration>| cache.put(Key::new(key), value.clone(), vec![], ttl);

        // noeviction: at the limit, writes are refused and nothing is removed
        let cache = Cache::new(4);
        for i in 0..1000 { put(&cache, format!("old{i}"), None).unwrap(); }
        // Each key is charged for its own text as well as its value and the fixed overhead
        assert_eq!(cache.used_memory(), 1000 * per_key + (0..1000).map(|i| format!("old{i}").len()).sum::<usize>());
        // ...and for its tags, so many or long tags cannot grow the cache past the limit unnoticed
        let tagged = Cache::new(1);
        tagged.put(Key::new("k"), String::new(), vec![Tag::new("a-long-tag"), Tag::new("b")], None).unwrap();
        assert_eq!(tagged.used_memory(), ENTRY_OVERHEAD + 1 + (10 + TAG_OVERHEAD) + (1 + TAG_OVERHEAD));
        tagged.set_tags("k", vec![]).unwrap();
        assert_eq!(tagged.used_memory(), ENTRY_OVERHEAD + 1);
        cache.set_eviction(999 * per_key, EvictionPolicy::NoEviction);
        assert_eq!(put(&cache, "more".into(), None), Err("out_of_memory"));
        assert_eq!((cache.len(), cache.evictions()), (1000, 0));

        // allkeys-lru, switched on while running: the key that was read survives, old unread keys go
        cache.set_eviction(1000 * per_key, EvictionPolicy::AllKeysLru);
        std::thread::sleep(Duration::from_millis(150));
        assert!(cache.get(&Key::new("old7")).is_some());
        for i in 0..10 { put(&cache, format!("new{i}"), None).unwrap(); }
        assert!(cache.used_memory() <= 1001 * per_key, "one write may overshoot, no more");
        assert!(cache.evictions() >= 9);
        assert!(cache.get(&Key::new("old7")).is_some(), "recently read key was evicted");
        assert!((0..10).all(|i| cache.get(&Key::new(format!("new{i}"))).is_some()), "fresh keys were evicted");

        // allkeys-lfu: a key read often outlives keys read once
        cache.set_eviction(cache.used_memory(), EvictionPolicy::AllKeysLfu);
        for _ in 0..2000 { cache.get(&Key::new("old7")); }
        for i in 0..10 { put(&cache, format!("lfu{i}"), None).unwrap(); }
        assert!(cache.get(&Key::new("old7")).is_some(), "frequently read key was evicted");

        // volatile-ttl: only keys with a TTL are candidates, soonest to expire first
        let cache = Cache::new(4);
        for i in 0..200 { put(&cache, format!("keep{i}"), None).unwrap(); }
        for i in 0..200 { put(&cache, format!("soon{i}"), Some(Duration::from_secs(10))).unwrap(); }
        for i in 0..200 { put(&cache, format!("later{i}"), Some(Duration::from_secs(10_000))).unwrap(); }
        cache.set_eviction(cache.used_memory(), EvictionPolicy::VolatileTtl);
        for i in 0..50 { put(&cache, format!("extra{i}"), Some(Duration::from_secs(10_000))).unwrap(); }
        assert!((0..200).all(|i| cache.get(&Key::new(format!("keep{i}"))).is_some()), "a key without TTL was evicted");
        let left = |prefix: &str| (0..200).filter(|i| cache.get(&Key::new(format!("{prefix}{i}"))).is_some()).count();
        assert!(left("soon") < 165 && left("later") > 185, "soon={} later={}", left("soon"), left("later"));

        // volatile policy with nothing volatile left to remove: refuse instead of touching permanent keys
        let cache = Cache::new(2);
        for i in 0..50 { put(&cache, format!("keep{i}"), None).unwrap(); }
        cache.set_eviction(10 * per_key, EvictionPolicy::VolatileLru);
        assert_eq!(put(&cache, "more".into(), None), Err("out_of_memory"));
        assert_eq!(cache.len(), 50);

        // Churn without memory pressure must not grow the candidate pool forever
        let cache = Cache::new(1);
        cache.set_eviction(1 << 30, EvictionPolicy::AllKeysRandom);
        for i in 0..20_000 { put(&cache, format!("churn{i}"), None).unwrap(); cache.invalidate_key(&Key::new(format!("churn{i}"))); }
        assert!(cache.shards[0].pool.lock().len() <= 1025, "pool leaked: {}", cache.shards[0].pool.lock().len());
        cache.set_eviction(0, EvictionPolicy::AllKeysRandom);
        assert!(cache.shards[0].pool.lock().is_empty());

        // Redis clients: CONFIG GET/SET and the OOM error
        let cache = Cache::new(2);
        let config = TagCacheConfig::default();
        let auth = AuthState::new(Credentials { username: "admin".into(), password: "secret".into() }, &config, PathBuf::new());
        let mut authed = true;
        let mut redis = |command: &[&str]| { let mut out = Vec::new(); exec_resp_command(&cache, &auth, &mut authed, command, &mut out); String::from_utf8(out).unwrap() };
        assert_eq!(redis(&["CONFIG", "GET", "maxmemory-policy"]), "*2\r\n$16\r\nmaxmemory-policy\r\n$11\r\nallkeys-lru\r\n");
        assert_eq!(redis(&["CONFIG", "SET", "maxmemory", "1kb"]), "+OK\r\n");
        assert_eq!(redis(&["CONFIG", "SET", "maxmemory-policy", "noeviction"]), "+OK\r\n");
        assert!(redis(&["CONFIG", "SET", "maxmemory-policy", "bogus"]).starts_with("-ERR"));
        assert_eq!(cache.eviction(), (1024, EvictionPolicy::NoEviction));
        for i in 0..4 { redis(&["SET", &format!("k{i}"), &value]); }
        assert!(redis(&["SET", "k9", "v"]).starts_with("-OOM "));
        assert!(redis(&["INFO"]).contains("maxmemory_policy:noeviction"));
        assert!(TagCacheConfig { cache: CacheConfig { eviction_policy: "nope".into(), ..Default::default() }, ..Default::default() }.validate().is_err());
    }

    // Starts one in-process cluster node per listener; nodes without a listener stay down.
    async fn start_cluster(names: &[&str], listeners: Vec<tokio::net::TcpListener>) -> Vec<Arc<AppState>> {
        let mut config = TagCacheConfig::default();
        config.cluster.secret = "test-secret-0123456789".into();
        config.cluster.nodes = names.iter().enumerate().map(|(i, name)| ClusterNode {
            name: name.to_string(),
            // A node without a listener gets a port nothing listens on
            http_port: listeners.get(i).map_or(1, |l| l.local_addr().unwrap().port()),
            ..Default::default()
        }).collect();
        let mut states = Vec::new();
        for (i, listener) in listeners.into_iter().enumerate() {
            config.cluster.node = names[i].to_string();
            config.validate().unwrap();
            let cache = Arc::new(Cache::new(4));
            let cluster = Cluster::new(&config.cluster, 1 << 20).unwrap().unwrap();
            cache.cluster.set(cluster.clone()).unwrap();
            let auth = Arc::new(AuthState::new(Credentials { username: "admin".into(), password: "password".into() }, &config, PathBuf::from("unused.conf")));
            let state = Arc::new(AppState { cache, auth, system: Arc::new(parking_lot::Mutex::new(System::new())), cluster: Some(cluster) });
            let app = build_app(state.clone(), None, 1 << 20).unwrap();
            tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
            states.push(state);
        }
        states
    }

    #[test]
    fn cluster_slots_match_redis() {
        // Reference values from Redis: CLUSTER KEYSLOT foo / bar
        assert_eq!((Cluster::slot("foo"), Cluster::slot("bar")), (12182, 5061));
        assert_eq!(Cluster::slot("{user1000}.following"), Cluster::slot("user1000"));
        assert_eq!(Cluster::slot("{}.x"), Cluster::slot("{}.x")); // empty braces: whole key is hashed
        assert_ne!(Cluster::slot("{}a"), Cluster::slot("{}b"));
        assert_eq!(percent_decode("a%2Fb%20c%zz%C3%BC"), "a/b c%zzü");
        for count in [1, 2, 3, 5, 7, 16] {
            let config = ClusterConfig { node: "n0".into(), secret: "s".into(), nodes: (0..count).map(|i| ClusterNode { name: format!("n{i}"), ..Default::default() }).collect() };
            let cluster = Cluster::new(&config, 0).unwrap().unwrap();
            // Ranges are contiguous, cover every slot, and agree with owner()
            let mut next = 0;
            for index in 0..count {
                let (first, last) = cluster.slot_range(index);
                assert_eq!(first, next);
                assert!(last >= first);
                assert_eq!((first * count / CLUSTER_SLOTS, last * count / CLUSTER_SLOTS), (index, index));
                next = last + 1;
            }
            assert_eq!(next, CLUSTER_SLOTS);
        }
        let mut config = TagCacheConfig::default();
        config.cluster.nodes = vec![ClusterNode { name: "a".into(), ..Default::default() }];
        assert!(config.validate().is_err(), "a cluster without node name and secret must be rejected");
        assert!(Cluster::new(&ClusterConfig::default(), 0).unwrap().is_none());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn cluster_routes_keys_and_fans_out_tags() {
        let mut listeners = Vec::new();
        for _ in 0..3 { listeners.push(tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap()); }
        let ports: Vec<u16> = listeners.iter().map(|l| l.local_addr().unwrap().port()).collect();
        let nodes = start_cluster(&["a", "b", "c"], listeners).await;
        let http = reqwest::Client::new();
        let url = |node: usize, path: &str| format!("http://127.0.0.1:{}{}", ports[node], path);
        let json = |response: reqwest::Response| async move { response.json::<serde_json::Value>().await.unwrap() };

        // Writes through node a land on the node that owns each key, and only there
        for i in 0..60 {
            let body = serde_json::json!({"key": format!("k/{i} ü"), "value": i.to_string(), "tags": ["all", if i % 2 == 0 { "even" } else { "odd" }]});
            assert!(http.post(url(0, "/put")).basic_auth("admin", Some("password")).json(&body).send().await.unwrap().status().is_success());
        }
        let cluster = nodes[0].cluster.clone().unwrap();
        let held: Vec<usize> = nodes.iter().map(|n| n.cache.len()).collect();
        assert_eq!(held.iter().sum::<usize>(), 60);
        assert!(held.iter().all(|count| *count > 5), "keys are not spread over the nodes: {held:?}");
        for i in 0..60 {
            let key = format!("k/{i} ü");
            assert!(nodes[cluster.owner(&key)].cache.peek(&key, |_| ()).is_some(), "{key} is not on its owner");
        }

        // Reads through any node, key in the path (percent-encoded) or in the body
        for i in 0..60 {
            let path = format!("/get/k%2F{i}%20%C3%BC");
            assert_eq!(json(http.get(url(i % 3, &path)).basic_auth("admin", Some("password")).send().await.unwrap()).await["value"], i.to_string());
        }
        let entry = json(http.get(url(1, "/keys/k%2F7%20%C3%BC?raw=true")).basic_auth("admin", Some("password")).send().await.unwrap()).await;
        assert_eq!((entry["key"].as_str(), entry["value"].as_str()), (Some("k/7 ü"), Some("7")));

        // Questions about tags, listings and stats are answered by all nodes together
        let get = |node: usize, path: &'static str| { let (http, url) = (http.clone(), url(node, path)); async move { http.get(url).basic_auth("admin", Some("password")).send().await.unwrap().json::<serde_json::Value>().await.unwrap() } };
        assert_eq!(get(2, "/keys-by-tag?tag=even").await["keys"].as_array().unwrap().len(), 30);
        assert_eq!(get(2, "/keys-by-tag?tag=all&limit=7").await["keys"].as_array().unwrap().len(), 7);
        assert_eq!(get(1, "/keys").await["keys"].as_array().unwrap().len(), 60);
        let stats = get(1, "/stats").await;
        assert_eq!((stats["items"].as_u64(), stats["puts"].as_u64(), stats["nodes"].as_u64(), stats["shard_items"].as_array().map(Vec::len)), (Some(60), Some(60), Some(3), Some(12)));
        let found = json(http.post(url(0, "/search")).basic_auth("admin", Some("password")).json(&serde_json::json!({"tag_any": ["odd"], "limit": 25})).send().await.unwrap()).await;
        assert_eq!(found["keys"].as_array().unwrap().len(), 25);
        let bulk = json(http.post(url(2, "/keys/bulk/get")).basic_auth("admin", Some("password")).json(&serde_json::json!({"keys": ["k/1 ü", "k/2 ü", "k/3 ü", "nope"]})).send().await.unwrap()).await;
        assert_eq!(bulk["items"].as_array().unwrap().len(), 3);
        let status = get(0, "/cluster").await;
        assert_eq!(status["nodes"].as_array().unwrap().iter().filter(|n| n["up"] == true).count(), 3);
        assert_eq!(status["nodes"].as_array().unwrap().iter().map(|n| n["items"].as_u64().unwrap()).sum::<u64>(), 60);

        // The Redis and TCP protocols reach other nodes' keys too (run on node a)
        let state = nodes[0].clone();
        let other = (0..).map(|i| format!("r{i}")).find(|key| cluster.owner(key) != 0).unwrap();
        let mine = (0..).map(|i| format!("m{i}")).find(|key| cluster.owner(key) == 0).unwrap();
        let (other2, mine2) = (other.clone(), mine.clone());
        tokio::task::spawn(async move {
            let (other, mine) = (other2, mine2);
            let redis = |command: &[&str]| { let mut out = Vec::new(); exec_resp_command(&state.cache, &state.auth, &mut true, command, &mut out); String::from_utf8(out).unwrap() };
            assert_eq!(redis(&["SET", &other, "remote"]), "+OK\r\n");
            assert_eq!(redis(&["GET", &other]), "$6\r\nremote\r\n");
            assert!(state.cache.peek(&other, |_| ()).is_none(), "a forwarded key was stored locally");
            assert_eq!(redis(&["SET", &mine, "local"]), "+OK\r\n");
            assert!(redis(&["MGET", &other, &mine]).starts_with("-CROSSSLOT"));
            assert_eq!(redis(&["TC.TAG", &other, "all"]), ":1\r\n");
            let keys = redis(&["TC.KEYS", "all"]);
            assert!(keys.starts_with("*61\r\n") && keys.contains(&other), "{keys}");
            assert_eq!(redis(&["CLUSTER", "KEYSLOT", "foo"]), ":12182\r\n");
            assert!(redis(&["CLUSTER", "SLOTS"]).starts_with("*3\r\n*3\r\n:0\r\n:5461\r\n*3\r\n$9\r\n127.0.0.1\r\n"));
            assert_eq!(redis(&["CLUSTER", "NODES"]).matches("connected").count(), 3);
            assert!(redis(&["INFO"]).contains("cluster_enabled:1"));

            let tcp = |line: &str| { let mut out = Vec::new(); exec_tcp_command(&state.cache, line, &mut out); String::from_utf8(out).unwrap() };
            assert_eq!(tcp(&format!("GET\t{other}")), "VALUE\tremote");
            assert_eq!(tcp(&format!("PUT\t{other}\t-\tall\tagain")), "OK");
            assert_eq!(tcp("KEYS_BY_TAG\teven").trim_start_matches("KEYS\t").split(',').count(), 30);
            assert_eq!(tcp("INV_TAG\todd"), "INV_TAG\t30");
            assert_eq!(redis(&["TC.INVTAG", "even"]), ":30\r\n");
        }).await.unwrap();

        // Invalidation by tag over HTTP reaches every node
        let removed = json(http.post(url(1, "/invalidate-tag")).basic_auth("admin", Some("password")).json(&serde_json::json!({"tag": "all"})).send().await.unwrap()).await;
        assert_eq!(removed["count"], 1, "only the key tagged again over Redis/TCP is left");
        assert_eq!(nodes.iter().map(|n| n.cache.len()).sum::<usize>(), 1, "the untagged local key remains");
        let flushed = json(http.post(url(2, "/flush")).basic_auth("admin", Some("password")).send().await.unwrap()).await;
        assert_eq!((flushed["count"].as_u64(), nodes.iter().map(|n| n.cache.len()).sum::<usize>()), (Some(1), 0));

        // Only clients with credentials, and only nodes with the secret, get in
        assert_eq!(http.get(url(0, "/get/x")).send().await.unwrap().status(), 401);
        assert_eq!(http.get(url(0, "/get/x")).header(CLUSTER_HEADER, "wrong").send().await.unwrap().status(), 401);
        assert_eq!(http.post(url(0, "/cluster/exec")).basic_auth("admin", Some("password")).json(&serde_json::json!({"tcp": "FLUSH"})).send().await.unwrap().status(), 403);
        assert_eq!(http.get(url(0, "/health")).send().await.unwrap().status(), 200);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn cluster_reports_a_node_that_is_down() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let nodes = start_cluster(&["a", "b"], vec![listener]).await; // b is never started
        let cluster = nodes[0].cluster.clone().unwrap();
        let (mine, lost) = ((0..).map(|i| format!("k{i}")).find(|k| cluster.owner(k) == 0).unwrap(), (0..).map(|i| format!("k{i}")).find(|k| cluster.owner(k) == 1).unwrap());
        let http = reqwest::Client::new();
        let put = |key: String| { let http = http.clone(); async move {
            http.post(format!("http://127.0.0.1:{port}/put")).basic_auth("admin", Some("password")).json(&serde_json::json!({"key": key, "value": "v", "tags": ["t"]})).send().await.unwrap()
        } };
        assert_eq!(put(mine).await.status(), 200);
        let refused = put(lost.clone()).await;
        assert_eq!(refused.status(), 503);
        assert_eq!(refused.json::<serde_json::Value>().await.unwrap(), serde_json::json!({"ok": false, "error": "node_unreachable", "node": "b"}));
        // The nodes that are up still invalidate, and say who was missed
        let removed: serde_json::Value = http.post(format!("http://127.0.0.1:{port}/invalidate-tag")).basic_auth("admin", Some("password")).json(&serde_json::json!({"tag": "t"})).send().await.unwrap().json().await.unwrap();
        assert_eq!((removed["count"].as_u64(), &removed["unreachable"]), (Some(1), &serde_json::json!(["b"])));
        let status: serde_json::Value = http.get(format!("http://127.0.0.1:{port}/cluster")).basic_auth("admin", Some("password")).send().await.unwrap().json().await.unwrap();
        assert_eq!((status["nodes"][0]["up"].as_bool(), status["nodes"][1]["up"].as_bool()), (Some(true), Some(false)));
        let state = nodes[0].clone();
        tokio::task::spawn(async move {
            let mut out = Vec::new();
            exec_resp_command(&state.cache, &state.auth, &mut true, &["GET", lost.as_str()], &mut out);
            assert!(out.starts_with(b"-CLUSTERDOWN"));
        }).await.unwrap();
    }

    #[tokio::test]
    async fn mcp_protocol_basics() {
        let client = TagCacheClient::new("127.0.0.1", 1); // nothing listens here
        let ask = |read_only: bool, message: serde_json::Value| { let client = &client; async move { mcp_handle(client, read_only, &message).await } };
        let init = ask(false, serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-03-26"}})).await.unwrap();
        assert_eq!((init["id"].as_i64(), init["result"]["protocolVersion"].as_str()), (Some(1), Some("2025-03-26")));
        let init = ask(false, serde_json::json!({"jsonrpc": "2.0", "id": "a", "method": "initialize", "params": {"protocolVersion": "1999-01-01"}})).await.unwrap();
        assert_eq!(init["result"]["protocolVersion"], MCP_PROTOCOL_VERSIONS[0]);
        assert!(ask(false, serde_json::json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).await.is_none());

        let names = |reply: serde_json::Value| reply["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        let all = ask(false, serde_json::json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})).await.unwrap();
        assert!(all["result"]["tools"].as_array().unwrap().iter().all(|t| t["inputSchema"]["type"] == "object" && t["description"].as_str().unwrap().len() > 20));
        assert_eq!(names(all).len(), 7);
        assert_eq!(names(ask(true, serde_json::json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})).await.unwrap()), ["cache_get", "cache_search", "cache_stats"]);

        // Read-only mode hides and refuses the writing tools; bad arguments and an unreachable server are tool errors
        let call = |read_only: bool, name: &str, arguments: serde_json::Value| ask(read_only, serde_json::json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": name, "arguments": arguments}}));
        assert_eq!(call(true, "cache_flush", serde_json::json!({"confirm": true})).await.unwrap()["error"]["code"], -32602);
        let refused = call(false, "cache_flush", serde_json::json!({})).await.unwrap();
        assert!(refused["result"]["isError"] == true && refused["result"]["content"][0]["text"].as_str().unwrap().contains("confirm=true"));
        assert_eq!(call(false, "cache_set", serde_json::json!({"key": "k"})).await.unwrap()["result"]["isError"], true);
        let down = call(false, "cache_get", serde_json::json!({"key": "k"})).await.unwrap();
        assert!(down["result"]["content"][0]["text"].as_str().unwrap().starts_with("Cannot reach the TagCache server"));
        assert_eq!(ask(false, serde_json::json!({"jsonrpc": "2.0", "id": 4, "method": "nope"})).await.unwrap()["error"]["code"], -32601);
        assert_eq!(path_segment("a/b c?ü"), "a%2Fb%20c%3F%C3%BC");
    }

    #[tokio::test]
    async fn redis_wire_parsing() {
        let mut line = String::new();
        let mut input: &[u8] = b"*3\r\n$3\r\nSET\r\n$1\r\nk\r\n$5\r\na\r\nb\r\r\nPING\r\n";
        let set = read_resp_command(&mut input, 1024, &mut line).await.unwrap().unwrap();
        assert_eq!(set, [b"SET".to_vec(), b"k".to_vec(), b"a\r\nb\r".to_vec()]);
        assert_eq!(read_resp_command(&mut input, 1024, &mut line).await.unwrap().unwrap(), [b"PING".to_vec()]);
        assert!(read_resp_command(&mut input, 1024, &mut line).await.unwrap().is_none());
        let mut too_big: &[u8] = b"*1\r\n$9999\r\n";
        assert!(read_resp_command(&mut too_big, 1024, &mut line).await.is_err());
    }

    #[test]
    fn config_partial_file_and_validation() {
        // A file only needs the values it changes
        let config: TagCacheConfig = toml::from_str("[server]\nhttp_port = 9090\n").unwrap();
        assert_eq!((config.server.http_port, config.server.tcp_port, config.cache.max_key_length), (9090, 1984, 1024));
        assert!(config.validate().is_ok());
        let clash: TagCacheConfig = toml::from_str("[server]\nhttp_port = 1984\n").unwrap();
        assert!(clash.validate().is_err());
    }

    #[test]
    fn rfc3339_timestamps() {
        let at = |secs: u64| rfc3339_utc(UNIX_EPOCH + Duration::from_secs(secs));
        assert_eq!(at(0), "1970-01-01T00:00:00.000000+00:00");
        assert_eq!(at(951_782_399), "2000-02-28T23:59:59.000000+00:00");
        assert_eq!(at(951_782_400), "2000-02-29T00:00:00.000000+00:00"); // leap day
        assert_eq!(at(1_735_689_599), "2024-12-31T23:59:59.000000+00:00");
        assert_eq!(at(4_102_444_800), "2100-01-01T00:00:00.000000+00:00");
    }

    #[test]
    fn tokens_expire() {
        let mut config = TagCacheConfig::default();
        let creds = || Credentials { username: "u".into(), password: "p".into() };
        let auth = AuthState::new(creds(), &config, PathBuf::from("unused.conf"));
        let token = auth.issue_token();
        assert!(auth.validate_token(&token) && !auth.validate_token("nope"));
        assert!(auth.validate_basic("u", "p") && !auth.validate_basic("u", "x"));
        // TCP protocol AUTH: both forms, case-insensitive, and non-AUTH commands are left alone
        assert_eq!(tcp_auth(&auth, "AUTH\twrong"), Some(true)); // not required: always accepted
        let mut auth = auth; auth.tcp_require_auth = true;
        assert_eq!(tcp_auth(&auth, "AUTH\tp"), Some(true));
        assert_eq!(tcp_auth(&auth, "auth\tu\tp"), Some(true));
        assert_eq!(tcp_auth(&auth, "AUTH\tu\tx"), Some(false));
        assert_eq!(tcp_auth(&auth, "AUTH"), Some(false));
        assert_eq!(tcp_auth(&auth, "ADD\tk\t-\t-\tv"), None);

        config.authentication.token_lifetime_seconds = 0; // never expires
        assert!(AuthState::new(creds(), &config, PathBuf::new()).issue_token().len() == 48);

        let mut short = AuthState::new(creds(), &config, PathBuf::new());
        short.token_lifetime = Some(Duration::from_millis(1));
        let token = short.issue_token();
        std::thread::sleep(Duration::from_millis(10));
        assert!(!short.validate_token(&token));
        short.purge_expired_tokens();
        assert!(short.tokens.is_empty());
    }

    // Hammer every write path on a small key/tag space, then require the index to be exact.
    // A lock-order mistake shows up here as a hang; a race as an inconsistent index.
    #[test]
    fn concurrent_mixed_operations_stay_consistent() {
        let cache = Arc::new(Cache::new(4));
        let workers: Vec<_> = (0..8u64).map(|worker| {
            let cache = cache.clone();
            std::thread::spawn(move || {
                let mut seed = worker * 7919 + 1;
                let mut next = move |n: u64| { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (seed >> 33) % n };
                for _ in 0..20_000 {
                    let key = Key::new(format!("k{}", next(64)));
                    let tag = |n: u64| Tag::new(format!("t{}", n));
                    match next(10) {
                        0..=2 => { cache.put(key, "value".into(), vec![tag(next(8)), tag(next(8))], Some(Duration::from_millis(next(20)))).unwrap(); }
                        3 => { let _ = cache.add(key, "1".into(), vec![tag(next(8))], None).unwrap(); }
                        4 => { let _ = cache.increment(key, 1, vec![tag(next(8))], None); }
                        5 => { cache.invalidate_key(&key); }
                        6 => { cache.invalidate_tag(&tag(next(8))); }
                        7 => { cache.invalidate_tags_all(&[tag(next(8)), tag(next(8))]); }
                        8 => { cache.get_keys_by_tag(&tag(next(8))); if next(200) == 0 { cache.flush_all(); } if next(50) == 0 { cache.cleanup_expired(); } }
                        _ => { cache.get(&key); }
                    }
                }
            })
        }).collect();
        for worker in workers { worker.join().unwrap(); }
        assert_index_consistent(&cache);
    }
}
