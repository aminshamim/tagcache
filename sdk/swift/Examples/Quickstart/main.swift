// Run with a TagCache server on localhost:  swift run Quickstart
import Foundation
import TagCache

let cache = TagCache(url: URL(string: "http://127.0.0.1:8888")!, username: "admin", password: "password")

// Store two users, tagged by what they belong to, for one minute.
try await cache.set("demo:user:1", #"{"name":"Ada"}"#, tags: ["demo:users", "demo:team:blue"], ttl: 60)
try await cache.set("demo:user:2", #"{"name":"Lin"}"#, tags: ["demo:users", "demo:team:red"], ttl: 60)

print(try await cache.get("demo:user:1") ?? "nil")           // {"name":"Ada"}
print(try await cache.keysByTag("demo:users").sorted())      // ["demo:user:1", "demo:user:2"]

// Team blue changed: drop everything that depended on it, in one call.
print(try await cache.invalidateTag("demo:team:blue"))       // 1
print(try await cache.get("demo:user:1") ?? "nil")           // nil
if let entry = try await cache.getEntry("demo:user:2") {
    print(entry.key, entry.tags.sorted(), entry.ttlMs ?? 0)  // demo:user:2 ["demo:team:red", "demo:users"] 59990
}

_ = try await cache.invalidateTag("demo:users")
