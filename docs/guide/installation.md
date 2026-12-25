# Installation

## Pre-built Binaries (Recommended)

Download the latest binaries from our [GitHub Releases](https://github.com/aminshamim/tagcache/releases/latest) page.

### macOS (Intel & Apple Silicon)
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

### Linux (x86_64 & ARM64)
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

### Windows
```bash
# Download and extract
curl -L -o tagcache-windows-x86_64.zip \
  https://github.com/aminshamim/tagcache/releases/latest/download/tagcache-windows-x86_64.zip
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

## RHEL/CentOS/Fedora (RPM)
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

## Alpine Linux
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
| **Debian / Ubuntu** | x86_64 | `tagcache-linux-amd64.deb` |
| **Debian / Ubuntu** | ARM64 | `tagcache-linux-arm64.deb` |
| **Fedora / RHEL** | x86_64 | `tagcache-linux-x86_64.rpm` |
| **Fedora / RHEL** | ARM64 | `tagcache-linux-aarch64.rpm` |

The musl archives are fully static: they run on Alpine and on any other Linux, whatever its C library.
The `.deb` and `.rpm` files are also published under versioned names (`tagcache_X.Y.Z_amd64.deb`, `tagcache-X.Y.Z-1.x86_64.rpm`).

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
