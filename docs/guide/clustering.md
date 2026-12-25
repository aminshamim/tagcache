# Clustering

One server holds as much as its memory allows. A cluster spreads the keys over several servers, so capacity and throughput grow with every node you add.

- **Any node answers for the whole cluster.** Send a request to whichever node you like; if the key lives on another node, the request is passed on. Tag invalidation, key listings, search, stats and flush run on every node and the answers are combined. The dashboard on any node shows the whole cluster.
- **Redis Cluster clients work unchanged.** TagCache answers `CLUSTER SLOTS`, `CLUSTER SHARDS` and `CLUSTER NODES` and uses the same key-to-slot rule as Redis (CRC16, 16384 slots, `{hash tags}`), so a cluster-aware client sends each key straight to the node that owns it. Plain (non-cluster) Redis clients work too; their commands are forwarded when needed.
- **There are no copies.** Each key lives on exactly one node. While a node is down its share of the keys is unavailable (`503 node_unreachable` over HTTP, `CLUSTERDOWN` on the Redis port); when it comes back it starts empty and refills, like after any cache miss. Tag invalidation keeps working on the nodes that are up and lists the ones it could not reach in `"unreachable"`.

## Setting it up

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

## What to know before relying on it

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

