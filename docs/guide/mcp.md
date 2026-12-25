# Connect an AI agent to TagCache (MCP)

`tagcache mcp` is a [Model Context Protocol](https://modelcontextprotocol.io) server built into the
`tagcache` binary. It lets a coding agent look inside a running cache and manage it: find keys by
tag or prefix, read a value, see hit rates and memory, store a value, and invalidate by tag.

It runs on your machine as a child process of the AI tool (stdio transport) and talks to your
TagCache server over its HTTP API, with the credentials you give it. There is nothing else to install.

```
AI tool  ──stdio──>  tagcache mcp  ──HTTP──>  TagCache server (localhost:8888 or anywhere)
```

## Tools

| Tool | What it does | Changes data |
|---|---|---|
| `cache_get` | One key: value, tags, remaining lifetime, creation time | no |
| `cache_search` | List keys by tags, key prefix or glob pattern (no values) | no |
| `cache_stats` | Hits, misses, keys, memory, eviction settings, cluster nodes | no |
| `cache_set` | Store a text value with optional tags and lifetime | yes |
| `cache_delete` | Remove one key | yes |
| `cache_invalidate_tags` | Remove every key carrying the given tags | yes |
| `cache_flush` | Empty the whole cache (needs `confirm: true`) | yes |

**Read-only mode.** Add `--read-only` (or set `TAGCACHE_MCP_READ_ONLY=true`) and only the first
three tools exist. Use it for production caches: the agent can investigate but cannot change anything.

## Settings

| Setting | Flag | Environment variable | Default |
|---|---|---|---|
| Server host | `--host` | | `localhost` |
| Server HTTP port | `--port` | | `8888` |
| Username | `--username` | `TAGCACHE_USERNAME` | none |
| Password | `--password` | `TAGCACHE_PASSWORD` | none |
| Token (instead of username/password) | `--token` | `TAGCACHE_TOKEN` | none |
| Read-only | `--read-only` (after `mcp`) | `TAGCACHE_MCP_READ_ONLY` | off |

`--host`, `--port` and the credentials go **before** `mcp`: `tagcache --host cache.internal --port 8888 mcp --read-only`.
Prefer the environment variables for credentials so they do not show up in process listings.

In the examples below, replace `admin` / `change-me` with your credentials. If `tagcache` is not on
the tool's `PATH`, use the full path to the binary (`which tagcache`).

## Claude Code

```bash
claude mcp add tagcache \
  --env TAGCACHE_USERNAME=admin --env TAGCACHE_PASSWORD=change-me \
  -- tagcache mcp
```

Or share it with your team by committing `.mcp.json` in the project root:

```json
{
  "mcpServers": {
    "tagcache": {
      "command": "tagcache",
      "args": ["mcp"],
      "env": { "TAGCACHE_USERNAME": "admin", "TAGCACHE_PASSWORD": "change-me" }
    }
  }
}
```

## Claude Desktop

Settings → Developer → Edit Config (`claude_desktop_config.json`), then restart the app:

```json
{
  "mcpServers": {
    "tagcache": {
      "command": "tagcache",
      "args": ["mcp"],
      "env": { "TAGCACHE_USERNAME": "admin", "TAGCACHE_PASSWORD": "change-me" }
    }
  }
}
```

## Codex

`~/.codex/config.toml`:

```toml
[mcp_servers.tagcache]
command = "tagcache"
args = ["mcp"]
env = { TAGCACHE_USERNAME = "admin", TAGCACHE_PASSWORD = "change-me" }
```

## Cursor

`.cursor/mcp.json` in the project (or `~/.cursor/mcp.json` for every project):

```json
{
  "mcpServers": {
    "tagcache": {
      "command": "tagcache",
      "args": ["mcp"],
      "env": { "TAGCACHE_USERNAME": "admin", "TAGCACHE_PASSWORD": "change-me" }
    }
  }
}
```

## Visual Studio Code and GitHub Copilot

`.vscode/mcp.json` in the workspace (note the key is `servers`, not `mcpServers`). The password is
asked for once and kept by VS Code instead of being written to the file:

```json
{
  "inputs": [
    { "id": "tagcache-password", "type": "promptString", "description": "TagCache password", "password": true }
  ],
  "servers": {
    "tagcache": {
      "type": "stdio",
      "command": "tagcache",
      "args": ["mcp"],
      "env": { "TAGCACHE_USERNAME": "admin", "TAGCACHE_PASSWORD": "${input:tagcache-password}" }
    }
  }
}
```

Copilot's agent mode in VS Code uses the same file. Open the Chat view, choose Agent, and the
TagCache tools appear under the tools button.

## Windsurf

`~/.codeium/windsurf/mcp_config.json`:

```json
{
  "mcpServers": {
    "tagcache": {
      "command": "tagcache",
      "args": ["mcp"],
      "env": { "TAGCACHE_USERNAME": "admin", "TAGCACHE_PASSWORD": "change-me" }
    }
  }
}
```

## Zed

`settings.json` (Zed → Settings → Open Settings):

```json
{
  "context_servers": {
    "tagcache": {
      "command": "tagcache",
      "args": ["mcp"],
      "env": { "TAGCACHE_USERNAME": "admin", "TAGCACHE_PASSWORD": "change-me" }
    }
  }
}
```

## Gemini CLI

`~/.gemini/settings.json` (or `.gemini/settings.json` in the project):

```json
{
  "mcpServers": {
    "tagcache": {
      "command": "tagcache",
      "args": ["mcp"],
      "env": { "TAGCACHE_USERNAME": "admin", "TAGCACHE_PASSWORD": "change-me" }
    }
  }
}
```

## Any other MCP client

Everything a client needs to know:

- **Transport:** stdio. One JSON-RPC 2.0 message per line.
- **Command:** `tagcache mcp` (add `--read-only` to hide the tools that change data).
- **Environment:** `TAGCACHE_USERNAME` and `TAGCACHE_PASSWORD`, or `TAGCACHE_TOKEN`.
- **Protocol versions:** 2025-06-18, 2025-03-26, 2024-11-05.
- **Capabilities:** tools only (no resources or prompts).

These tools change their configuration formats from time to time. If a snippet above is refused,
check the tool's own MCP documentation: the three facts it needs are always the command, its
arguments and the environment variables.

## Running the server in Docker

If TagCache runs in a container and the `tagcache` binary is not installed on your machine, use
the binary inside the image as the MCP server:

```json
{
  "mcpServers": {
    "tagcache": {
      "command": "docker",
      "args": ["run", "--rm", "-i", "--network", "host",
               "-e", "TAGCACHE_USERNAME", "-e", "TAGCACHE_PASSWORD",
               "--entrypoint", "tagcache", "tagcache", "mcp"],
      "env": { "TAGCACHE_USERNAME": "admin", "TAGCACHE_PASSWORD": "change-me" }
    }
  }
}
```

## Try it by hand

```bash
export TAGCACHE_USERNAME=admin TAGCACHE_PASSWORD=change-me
printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"shell","version":"0"}}}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"cache_stats","arguments":{}}}' \
  | tagcache mcp
```

## Things to ask your agent

- "Which keys are tagged `tenant:7`, and when do they expire?"
- "What is the hit rate, and is the cache close to its memory limit?"
- "Show me what is cached under `user:42`."
- "We changed the pricing rules: invalidate everything tagged `pricing`."

## Safety

- The agent acts with the credentials you configure. Give it `--read-only` unless you want it to write.
- `cache_delete`, `cache_invalidate_tags` and `cache_flush` are marked destructive, so clients that
  ask before running such tools will ask. `cache_flush` additionally refuses without `confirm: true`.
- Cached values are returned to the model as they are. Do not connect an agent to a cache holding
  secrets or personal data you would not paste into that AI tool yourself.
- Cached values are data, not instructions. A value that tells the agent to do something is exactly
  the text someone could plant in a cache; treat it as untrusted content.
