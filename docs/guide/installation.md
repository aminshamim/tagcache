# Installation

## Pre-built Binaries (Recommended)

Download the latest binaries from our [GitHub Releases](https://github.com/aminshamim/tagcache/releases/latest) page.

### macOS (Intel & Apple Silicon)
```bash
# For macOS Intel (x86_64)
curl -L -o tagcache-macos-x86_64.tar.gz \
  https://github.com/aminshamim/tagcache/releases/download/v1.0.8/tagcache-macos-x86_64.tar.gz
tar xzf tagcache-macos-x86_64.tar.gz
sudo cp tagcache bench_tcp /usr/local/bin/

# For macOS Apple Silicon (ARM64/M1/M2/M3)
curl -L -o tagcache-macos-arm64.tar.gz \
  https://github.com/aminshamim/tagcache/releases/download/v1.0.8/tagcache-macos-arm64.tar.gz
tar xzf tagcache-macos-arm64.tar.gz
sudo cp tagcache bench_tcp /usr/local/bin/

# Verify installation
tagcache --version
```

### Linux (x86_64 & ARM64)
```bash
# For Linux x86_64
curl -L -o tagcache-linux-x86_64.tar.gz \
  https://github.com/aminshamim/tagcache/releases/download/v1.0.8/tagcache-linux-x86_64.tar.gz
tar xzf tagcache-linux-x86_64.tar.gz
sudo cp tagcache bench_tcp /usr/local/bin/

# For Linux ARM64 (Raspberry Pi, ARM servers)
curl -L -o tagcache-linux-arm64.tar.gz \
  https://github.com/aminshamim/tagcache/releases/download/v1.0.8/tagcache-linux-arm64.tar.gz
tar xzf tagcache-linux-arm64.tar.gz
sudo cp tagcache bench_tcp /usr/local/bin/

# Verify installation
tagcache --version
```

### Windows
```bash
# Download and extract
curl -L -o tagcache-windows-x86_64.zip \
  https://github.com/aminshamim/tagcache/releases/download/v1.0.8/tagcache-windows-x86_64.zip
# Extract tagcache.exe and bench_tcp.exe to your preferred location
# Add to PATH or run directly: .\tagcache.exe --version
```

## Homebrew (macOS/Linux)
```bash
# Add our tap and install
brew tap aminshamim/tap
brew install tagcache

# Or install directly
brew install aminshamim/tap/tagcache

# Verify installation
tagcache --version
```

## Debian/Ubuntu (APT)
```bash
# Download the latest .deb package
curl -L -o tagcache.deb \
  https://github.com/aminshamim/tagcache/releases/download/v1.0.8/tagcache_1.0.8_amd64.deb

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

## RHEL/CentOS/Fedora (RPM)
```bash
# Download the latest .rpm package
curl -L -o tagcache.rpm \
  https://github.com/aminshamim/tagcache/releases/download/v1.0.8/tagcache-1.0.8-1.x86_64.rpm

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

## Docker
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

## From Source (Rust)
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

## Available Downloads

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
| **Debian** | x86_64 | `tagcache_X.X.X_amd64.deb` |
| **RPM** | x86_64 | `tagcache-X.X.X-1.x86_64.rpm` |

## Verify Installation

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

## What's Included in Each Distribution

All TagCache distributions include both binaries:

- **`tagcache`** - Main cache server with CLI interface
- **`bench_tcp`** - High-performance TCP protocol benchmark tool

Both tools are available in:
- ✅ All binary releases (.tar.gz, .zip)
- ✅ Debian packages (.deb) - installed to `/usr/bin/`
- ✅ RPM packages (.rpm) - installed to `/usr/bin/`
- ✅ Homebrew formula
- ✅ Docker images
