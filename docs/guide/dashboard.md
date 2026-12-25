# The dashboard

The server ships with a web dashboard. There is nothing to install: open the HTTP port in a browser
(<http://localhost:8888> by default) and sign in with the server's username and password.

::: tip Default sign-in
| | |
|---|---|
| **Address** | <http://localhost:8888> |
| **Username** | `admin` |
| **Password** | `password` |

These are the defaults on a fresh server. [Change them](authentication.md) before anyone else can reach it.
On another machine or port, use `http://<server address>:<HTTP port>`.
:::

## Overview

The first page shows the state of the cache at a glance: how many keys it holds, how much data is
stored (and the memory limit and evictions, if a limit is set), the hit rate, requests per second
over time, recently added keys, the most used tags, and how keys are spread over the internal shards.

![Overview page](/img/overview.png)

When the server is part of a [cluster](clustering.md), an extra card lists every node, the range of
key slots it owns, and whether it is answering.

![Cluster card with one node down](/img/cluster-card.png)

## Keys

Search keys by name or by tag, add a new key, and select several keys to delete them together.

![Keys page](/img/keys.png)

Click a key to open it. The side panel shows the value, its tags and its remaining time to live,
and lets you edit or delete the key.

![A key opened in the side panel](/img/drawer.png)

## Tags

Every tag in use, with the number of keys that carry it. From here you can see a tag's keys or
invalidate the tag, which removes all of them.

![Tags page](/img/tags.png)

## Activity

A running list of what you have done in the dashboard during this session.

## Settings

- **Memory limit.** Choose "no limit" or a limit in megabytes, and what the server removes when the
  cache is full. Changes apply immediately and are saved to the configuration file. See
  [Memory limit and eviction](eviction.md).
- **Replace the username and password.** Generates new credentials for the server.
- **Danger zone.** Empties the whole cache, after a confirmation.

![Memory limit settings](/img/settings-memory.png)

## Running the dashboard in development

The dashboard's source is in [`app/`](https://github.com/aminshamim/tagcache/tree/main/app)
(React, TypeScript, Vite). The release build embeds the compiled dashboard in the server binary.

```bash
cd app
npm install
npm run dev        # dashboard with live reload, talking to a server on localhost:8888
npm run build      # then `cargo build --release` to embed the new build in the server
```
