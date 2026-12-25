---
layout: home
title: TagCache
titleTemplate: Tag-aware in-memory cache server

features:
  - icon: 🏷️
    title: Invalidate by tag
    details: Give each key any number of tags. One call removes every key with a tag, or with all of several tags. No key lists to maintain.
    link: /reference/http-api
  - icon: 🟥
    title: Works with Redis clients
    details: A Redis-compatible port for string caching, so an existing Redis client can connect unchanged. Tags are available through extra commands.
    link: /reference/redis
  - icon: 🧹
    title: Memory limit and eviction
    details: Set a limit and choose from the eight Redis eviction policies. LRU is the default. Change it while the server runs.
    link: /guide/eviction
  - icon: 🧩
    title: Clustering
    details: Spread keys over several nodes. Any node answers for the whole cluster, and tag invalidation reaches every node.
    link: /guide/clustering
  - icon: 📦
    title: Ten client libraries
    details: Rust, JavaScript, Python, Go, .NET and ASP.NET Core, Java, Kotlin, PHP, Swift and Mojo, all with the same methods.
    link: /sdk/
  - icon: 🤖
    title: Built for AI agents
    details: A Model Context Protocol server is built into the binary, so Claude Code, Cursor, Codex and others can inspect and manage the cache.
    link: /guide/mcp
  - icon: 📊
    title: Dashboard included
    details: A web dashboard ships inside the server. Browse keys and tags, watch request rates, and change settings.
    link: /guide/dashboard
  - icon: 🔐
    title: Authentication
    details: Username and password, or tokens, on the HTTP and Redis ports. Optional on the TCP port, with no cost when it is off.
    link: /guide/authentication
  - icon: ⚙️
    title: One binary
    details: Server, command-line client, benchmark tool and dashboard in one file. Homebrew, .deb, .rpm, Docker and plain downloads.
    link: /guide/installation
---

<div class="tc-stats">
  <div class="tc-stat"><b>835k</b><span>reads per second, one request at a time</span></div>
  <div class="tc-stat"><b>6.8M</b><span>reads per second, pipelined</span></div>
  <div class="tc-stat"><b>0.41 ms</b><span>99th-percentile read latency</span></div>
  <div class="tc-stat"><b>1st of 7</b><span>in all five tests against Redis, Dragonfly, Valkey and others</span></div>
</div>

Measured on one laptop with every server in the same conditions. [How it was measured, and the full results](/benchmarks).

## Thirty seconds to a tagged cache

```bash
tagcache server                      # HTTP on 8888, TCP on 1984, Redis protocol on 6379

export TAGCACHE_USERNAME=admin TAGCACHE_PASSWORD=password
tagcache put user:1 '{"name":"Ada"}' --tags users,team:blue
tagcache put user:2 '{"name":"Lin"}' --tags users,team:red
tagcache get key user:1
tagcache flush tag team:blue         # user:1 is gone, user:2 stays
```

Then open <http://localhost:8888> for the dashboard. The [getting started guide](/guide/getting-started) walks through the same steps over HTTP and from code.
