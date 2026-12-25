# Benchmarks

TagCache was measured against six other cache servers under the same conditions. It came first in
all five tests. This page gives the numbers, exactly how they were produced, and what they do and
do not tell you.

::: tip Read this first
Everything here was measured on **one laptop**, with every server in a Docker container inside the
same Linux VM. That makes the comparison fair between servers, but the absolute numbers are not what
you will see on a production machine. Use the table to compare, and [measure on your own hardware](#run-it-yourself)
before relying on any figure.
:::

## Results

Thousands of operations per second, average of three 10-second rounds. Higher is better.

| Server | SET | GET | SET, pipeline 16 | GET, pipeline 16 | Mixed 1:10 |
|---|---:|---:|---:|---:|---:|
| **TagCache 1.0.8** | **814** | **835** | **5,922** | **6,791** | **834** |
| Dragonfly | 747 | 798 | 4,330 | 4,566 | 748 |
| Valkey 9 | 727 | 771 | 3,592 | 4,686 | 736 |
| Redis 8 | 705 | 728 | 4,893 | 6,098 | 747 |
| KeyDB | 688 | 704 | 1,536 | 2,054 | 655 |
| Memcached 1.6 | 682 | 637 | 1,102 | 5,518 | 636 |
| Garnet | 557 | 591 | 4,548 | 5,250 | 609 |

<BenchBars title="GET, one request at a time" unit="thousand ops/s" :rows="[['TagCache',835],['Dragonfly',798],['Valkey',771],['Redis',728],['KeyDB',704],['Memcached',637],['Garnet',591]]" />

<BenchBars title="GET, 16 requests per round trip" unit="thousand ops/s" :rows="[['TagCache',6791],['Redis',6098],['Memcached',5518],['Garnet',5250],['Valkey',4686],['Dragonfly',4566],['KeyDB',2054]]" />

<BenchBars title="SET, 16 requests per round trip" unit="thousand ops/s" :rows="[['TagCache',5922],['Redis',4893],['Garnet',4548],['Dragonfly',4330],['Valkey',3592],['KeyDB',1536],['Memcached',1102]]" />

**Mixed 1:10** is one write for every ten reads, the closest of the five to how a cache is normally used.

The three unpipelined columns are close together for a reason: with one request per round trip, the
network stack and the load generator are the limit, not the server. The pipelined columns, where
each round trip carries 16 requests, show more of what each server can do.

## Latency

99th-percentile latency in milliseconds, as seen by the load generator. Lower is better.

| Server | SET | GET | SET, pipeline 16 | GET, pipeline 16 | Mixed 1:10 |
|---|---:|---:|---:|---:|---:|
| **TagCache** | **0.43** | **0.41** | 1.45 | **0.80** | **0.41** |
| Redis | 0.61 | 0.58 | **1.37** | 0.94 | 0.53 |
| Dragonfly | 0.79 | 0.70 | 2.35 | 2.07 | 0.81 |
| Valkey | 0.77 | 0.67 | 1.75 | 1.71 | 0.80 |
| Memcached | 0.83 | 0.72 | 5.95 | 0.95 | 0.67 |
| Garnet | 1.16 | 1.01 | 1.93 | 1.72 | 0.83 |
| KeyDB | 1.66 | 2.10 | 3.58 | 2.94 | 2.04 |

TagCache had the lowest 99th-percentile latency in four of the five tests. Redis was slightly lower
on pipelined writes. Median latency was between 0.22 and 0.32 ms for every server in the
unpipelined tests.

## How it was measured

| | |
|---|---|
| **Machine** | One Apple M4 Max laptop. All containers ran in one Linux VM (arm64, 10 CPUs) |
| **Isolation** | One server at a time, pinned to 6 cores. The load generator was pinned to the other 4 |
| **Network** | Host networking over loopback, so no Docker network translation |
| **Load generator** | `memtier_benchmark`, 4 threads × 50 connections = 200 connections |
| **Workload** | 100-byte values, 100,000 keys chosen at random, 10 seconds per test, three rounds |
| **Servers** | TagCache 1.0.8, Redis 8, Valkey 9, Dragonfly, KeyDB, Garnet, Memcached 1.6, from their official images |
| **Threads** | 6 for every server that has the setting (Redis and Valkey I/O threads, KeyDB server threads, Dragonfly proactor threads, Memcached threads). Garnet ran with its defaults |
| **Persistence** | Off for every server |
| **Protocol** | The Redis protocol for all except Memcached, which used its text protocol |

Things that favour or handicap one side, stated plainly:

- **TagCache ran with authentication on**, as it does by default on its Redis port. The others ran without.
- **Defaults otherwise.** No server was tuned beyond the thread count. A specialist could probably get more out of any of them.
- **A laptop is a noisy place.** Rounds varied by a few percent, up to about 10% in the worst case, so treat gaps of that size as a tie.
- **String SET and GET only.** This says nothing about the data structures and features the other servers have and TagCache does not.

## The cost of the memory limit

Tracking what to evict costs a little on every read. Measured on a 4-core server with a 4 GB limit
that was never reached:

| Setting | GET, thousand ops/s | Change |
|---|---:|---:|
| No memory limit | 968–984 | |
| Limit set, `allkeys-lru` | 926–928 | about 5% lower |
| Limit set, `allkeys-lfu` | 902–907 | about 7% lower |

With no limit configured, nothing is tracked and there is no cost. See [Memory limit and eviction](guide/eviction.md).

## Cluster scaling

Three nodes with one core each, compared with a single one-core node, using a Redis Cluster client
so that every request goes straight to the node that owns the key:

| | One node | Three nodes |
|---|---:|---:|
| SET, thousand ops/s | 270–340 | 705–718 |
| GET, thousand ops/s | 315–350 | 481–781 |
| GET, pipeline 16, thousand ops/s | 3,300–3,700 | 4,100–4,800 |

Writes scaled close to linearly. Reads varied more from run to run.

A client that is **not** cluster-aware can still talk to any node, and the node forwards the request
to the owner, but forwarding is much slower: about 60–67 thousand operations per second in this
setup. Use a cluster-aware client when throughput matters. See [Clustering](guide/clustering.md).

## Run it yourself

The comparison above used `memtier_benchmark` against each server's Redis-compatible port:

```bash
# start a server pinned to 6 cores
docker run -d --network host --cpuset-cpus 0-5 <server image and its options>

# GET, one request per round trip, from 4 other cores
docker run --rm --network host --cpuset-cpus 6-9 redislabs/memtier_benchmark \
  -s 127.0.0.1 -p 6379 -a password \
  -t 4 -c 50 --test-time 10 --data-size 100 \
  --key-maximum 100000 --key-pattern R:R --ratio 0:1 --pipeline 1
```

Change `--ratio` to `1:0` for SET or `1:10` for the mixed test, and `--pipeline` to `16` for the
pipelined tests. Leave out `-a password` for servers running without a password.

TagCache also ships its own tools:

## Built-in TCP Benchmark Tool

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

### Example Output:
```
Benchmark config: host=127.0.0.1 port=1984 conns=32 duration=10s keys=100 mode=get ttl_ms=60000
Results:
Total ops: 1877859
Throughput: 187785.90 ops/sec
Latency (microseconds): min 19.4 p50 166.2 p90 224.4 p95 244.6 p99 289.9 max 914.4 avg 170.2
```

### Benchmark Options:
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

## HTTP Benchmarking via wrk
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
