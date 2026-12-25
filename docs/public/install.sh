#!/bin/sh
# TagCache installer for Debian and Ubuntu.
#
#   curl -fsSL https://aminshamim.github.io/tagcache/install.sh | sudo sh
#
# Adds the signed TagCache APT repository and installs the package. After that,
# `sudo apt install tagcache` and `sudo apt upgrade` work like for any other package.
set -eu

REPO=https://aminshamim.github.io/tagcache/apt
KEYRING=/usr/share/keyrings/tagcache.gpg
LIST=/etc/apt/sources.list.d/tagcache.list

die() { echo "tagcache install: $*" >&2; exit 1; }

[ "$(id -u)" -eq 0 ] || die "run as root, for example: curl -fsSL https://aminshamim.github.io/tagcache/install.sh | sudo sh"
command -v apt-get >/dev/null 2>&1 || die "this installer is for Debian and Ubuntu (apt). For other systems see https://aminshamim.github.io/tagcache/guide/installation"

arch=$(dpkg --print-architecture)
case "$arch" in
  amd64|arm64) ;;
  *) die "no package for architecture '$arch' (packages exist for amd64 and arm64)" ;;
esac

export DEBIAN_FRONTEND=noninteractive
if ! command -v curl >/dev/null 2>&1; then
  apt-get update -qq
  apt-get install -y -qq curl ca-certificates
fi

# Download to a temporary file first, so a failed download never leaves a broken keyring behind.
tmp=$(mktemp)
trap 'rm -f "$tmp"' EXIT
curl -fsSL "$REPO/tagcache.gpg" -o "$tmp" || die "could not download the repository key"
[ -s "$tmp" ] || die "the repository key came back empty"
install -m 0644 "$tmp" "$KEYRING"

echo "deb [signed-by=$KEYRING] $REPO stable main" > "$LIST"

apt-get update -qq
apt-get install -y tagcache

echo
echo "TagCache $(tagcache --version | awk '{print $2}') is installed."
cat <<'MSG'

Before you start it on a machine other people can reach, note the defaults:
  - it listens on every network interface (HTTP 8888, TCP 1984, Redis 6379)
  - the sign-in is admin / password
  - the TCP port (1984) asks for no password

To keep it on this machine only, with its own password:
  cfg() { sudo -u tagcache env TAGCACHE_CONFIG=/var/lib/tagcache/tagcache.conf tagcache config set "$@"; }
  cfg server.bind_address 127.0.0.1
  cfg security.tcp_require_auth true
  read -rsp 'New password: ' PW && echo && [ -n "$PW" ] && cfg authentication.password "$PW"; unset PW

MSG
if [ -d /run/systemd/system ]; then
  echo "Start it:   sudo systemctl enable --now tagcache"
else
  echo "Start it:   sudo -u tagcache env TAGCACHE_CONFIG=/var/lib/tagcache/tagcache.conf tagcache server"
fi
echo "Dashboard:  http://localhost:8888"
