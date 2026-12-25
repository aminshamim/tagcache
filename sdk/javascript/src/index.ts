/**
 * Client for TagCache, the in-memory cache with tag-based invalidation.
 *
 *     import { TagCache } from "tagcache-client";
 *
 *     const cache = new TagCache({ username: "admin", password: "password" });
 *     await cache.set("user:42", "Ada", { tags: ["users"], ttl: 60 });
 *     await cache.get("user:42");          // "Ada"
 *     await cache.invalidateTag("users");
 */
export { TagCache } from "./client.js";
export { ConnectionError, InvalidRequestError, ServerError, TagCacheError, UnauthorizedError } from "./errors.js";
export type { CounterOptions, Entry, SearchOptions, Stats, TagCacheOptions, WriteOptions } from "./types.js";
