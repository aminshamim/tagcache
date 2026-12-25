# TagCache client for JavaScript / TypeScript

Client for [TagCache](https://github.com/aminshamim/tagcache), the in-memory cache
with tag-based invalidation. Zero dependencies: it uses the global `fetch`, so it
runs on Node.js 18+, Deno, Bun and in browsers. Written in TypeScript; types included.

## Install

Not on npm yet. Until it is, install from a checkout of the repository:

```bash
cd tagcache/sdk/javascript && npm install && npm run build
npm install /path/to/tagcache/sdk/javascript   # in your project
```

Once published:

```bash
npm install tagcache
```

## Quickstart

```ts
import { TagCache } from "tagcache";

const cache = new TagCache({ url: "http://127.0.0.1:8888", username: "admin", password: "password" });

await cache.set("user:42", JSON.stringify({ name: "Ada" }), { tags: ["users", "tenant:7"], ttl: 60 });
await cache.get("user:42");             // '{"name":"Ada"}'  (null when missing)
await cache.invalidateTag("tenant:7");  // 1 — removes every key tagged tenant:7
```

A runnable version is in [`examples/quickstart.mjs`](examples/quickstart.mjs).

## Creating a client

```ts
new TagCache({ url, username, password, token, timeout })
```

| Option | Default | Meaning |
|---|---|---|
| `url` | `http://127.0.0.1:8888` | Base URL of the server. A trailing `/` is ignored. |
| `username`, `password` | none | Sent as HTTP Basic auth on every request. |
| `token` | none | Sent as `Authorization: Bearer <token>` instead of Basic auth when given. |
| `timeout` | `5` | **Seconds** allowed per request (fractions allowed), like `ttl`. |

A client holds only its settings: create one and share it. Connections are pooled
and reused by the runtime's `fetch`.

## Methods

Every method is `async`. Values are strings and are never parsed: storing `"42"`
returns `"42"`. Serialise objects yourself (`JSON.stringify` / `JSON.parse`).
`ttl` is in seconds (fractions allowed); leave it out for the server default
(normally: never expires).

| Method | Resolves to |
|---|---|
| `set(key, value, { tags?, ttl? })` | nothing. Stores the value, replacing what was there |
| `add(key, value, { tags?, ttl? })` | `true` if stored, `false` if the key already existed (the old value stays) |
| `get(key)` | the value, or `null` when missing |
| `getEntry(key)` | an `Entry`, or `null` when missing |
| `getMany(keys)` | `Map<string, string>` holding only the keys that exist |
| `delete(key)` | `true` if the key existed |
| `deleteMany(keys)` | number of keys removed |
| `increment(key, by = 1, { tags?, ttl? })` | the new integer value (a missing key starts at `by`) |
| `decrement(key, by = 1, { tags?, ttl? })` | the new integer value |
| `invalidateTag(tag)` | number of keys removed |
| `invalidateTags(tags, mode = "any")` | number of keys removed: those with at least one of the tags (`"any"`) or with every tag (`"all"`) |
| `keysByTag(tag, limit?)` | array of key names |
| `search({ tagAny?, tagAll?, prefix?, pattern?, limit? })` | array of `Entry` without values |
| `flush()` | number of keys removed. **Removes everything** |
| `stats()` | `Stats` |
| `health()` | `true` when the server is up; `false` (never a rejection) when it cannot be reached |

For `increment` / `decrement`, `tags` and `ttl` are only sent when you pass them;
when present they replace the key's tags and lifetime.

```ts
interface Entry {
  key: string;
  value: string | null;      // null in search results
  tags: string[];
  ttlMs: number | null;      // milliseconds remaining; null = never expires
  createdMs: number | null;  // Unix time in milliseconds
}

interface Stats {
  hits: number; misses: number; puts: number; invalidations: number;
  items: number; bytes: number; tags: number; evictions: number;
  usedMemory: number; maxMemory: number;
  hitRatio: number;          // 0..1
  evictionPolicy: string;
}
```

## Errors

Everything the client throws for a failed request extends `TagCacheError`:

| Class | When |
|---|---|
| `UnauthorizedError` | HTTP 401. |
| `InvalidRequestError` | The server refused the request. `.code` is its reason: `key_too_long`, `value_too_large`, `too_many_tags`, `tag_too_long`, `out_of_memory`, … An empty key is rejected locally with `empty_key`. |
| `ServerError` | Any other non-2xx status, in `.status`. |
| `ConnectionError` | Could not connect, timed out, or the reply was not JSON. The underlying error is in `.cause`. |

A missing key is never an error: `get` resolves to `null`, `delete` to `false`.

```ts
import { TagCache, TagCacheError, InvalidRequestError } from "tagcache";

try {
  await cache.increment("page:views");
} catch (error) {
  if (error instanceof InvalidRequestError) console.error("refused:", error.code);
  else if (error instanceof TagCacheError) console.error("cache unavailable:", error.message);
  else throw error;
}
```

Passing a non-string value to `set` / `add`, an unknown `mode`, or a `url` that
is not `http(s)://…` is a programming mistake and throws a plain `TypeError`.

## Running the tests

The tests are conformance tests against a running TagCache server. They only
touch keys and tags starting with `sdktest:javascript:`, clean up after
themselves and never call `flush()`.

```bash
tagcache server &          # or: docker run -p 8888:8888 tagcache
npm install
npm test                   # compiles with tsc, then runs node --test
```

| Variable | Default |
|---|---|
| `TAGCACHE_URL` | `http://127.0.0.1:8888` |
| `TAGCACHE_USERNAME` | `admin` |
| `TAGCACHE_PASSWORD` | `password` |

## License

MIT
