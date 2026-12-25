# Docker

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
