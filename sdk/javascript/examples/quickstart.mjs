// Run with a TagCache server on localhost:  npm run build && node examples/quickstart.mjs

import { TagCache } from "../dist/index.js"; // in your project: import { TagCache } from "tagcache-client";

const cache = new TagCache({ url: "http://127.0.0.1:8888", username: "admin", password: "password" });

// Store two users, tagged by what they belong to, for one minute.
await cache.set("demo:user:1", JSON.stringify({ name: "Ada" }), { tags: ["demo:users", "demo:team:blue"], ttl: 60 });
await cache.set("demo:user:2", JSON.stringify({ name: "Lin" }), { tags: ["demo:users", "demo:team:red"], ttl: 60 });

console.log(JSON.parse(await cache.get("demo:user:1"))); // { name: 'Ada' }
console.log(await cache.keysByTag("demo:users")); // [ 'demo:user:1', 'demo:user:2' ] (order not guaranteed)

// Team blue changed: drop everything that depended on it, in one call.
console.log(await cache.invalidateTag("demo:team:blue")); // 1
console.log(await cache.get("demo:user:1")); // null
console.log(await cache.getEntry("demo:user:2")); // { key: 'demo:user:2', value: ..., tags: [...], ttlMs: ..., createdMs: ... }

await cache.invalidateTag("demo:users");
