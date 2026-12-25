#!/bin/sh
# Check an installed TagCache: the version, both programs, and a put/get round trip.
#
#   verify-install.sh VERSION            the server is already running (a service, a container)
#   verify-install.sh VERSION --start    start `tagcache server` first and stop it afterwards
#
# Needs `tagcache` and `bench_tcp` on PATH. Talks to localhost:8888 (override with TAGCACHE_PORT)
# with the default sign-in. Plain POSIX sh, so it runs on Alpine and in Git Bash on Windows too.
set -eu

want=${1:?usage: verify-install.sh VERSION [--start]}
mode=${2:-}
port=${TAGCACHE_PORT:-8888}

got=$(tagcache --version)
case "$got" in
  *"$want"*) echo "ok: $got" ;;
  *) echo "FAIL: expected version $want, but \`tagcache --version\` says: $got"; exit 1 ;;
esac
command -v bench_tcp >/dev/null || { echo "FAIL: bench_tcp is not on PATH"; exit 1; }
echo "ok: bench_tcp is installed"

if [ "$mode" = --start ]; then
  dir=$(mktemp -d)
  TAGCACHE_CONFIG="$dir/tagcache.conf" PORT="$port" tagcache server >"$dir/server.log" 2>&1 &
  pid=$!
  trap 'kill $pid 2>/dev/null || true' EXIT
fi

i=0
until tagcache --port "$port" health >/dev/null 2>&1; do
  i=$((i + 1))
  if [ "$i" -ge 30 ]; then
    echo "FAIL: no answer from the server on port $port after 30 seconds"
    [ "$mode" = --start ] && cat "$dir/server.log"
    exit 1
  fi
  sleep 1
done
echo "ok: server answers on port $port"

export TAGCACHE_USERNAME=admin TAGCACHE_PASSWORD=password
tagcache --port "$port" put verify:install "hello from verify-install" --tags verify --ttl-ms 60000 >/dev/null
value=$(tagcache --port "$port" get key verify:install)
case "$value" in
  *"hello from verify-install"*) echo "ok: put and get work" ;;
  *) echo "FAIL: stored a value but read back: $value"; exit 1 ;;
esac
tagcache --port "$port" stats >/dev/null
echo "ok: all checks passed"
