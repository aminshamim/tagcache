// Run with a TagCache server on localhost:  dotnet run --project examples/Quickstart
using System.Text.Json;
using TagCache.Client;

using var cache = new TagCacheClient(new TagCacheOptions
{
    Url = new(Environment.GetEnvironmentVariable("TAGCACHE_URL") ?? "http://127.0.0.1:8888"),
    Username = Environment.GetEnvironmentVariable("TAGCACHE_USERNAME") ?? "admin",
    Password = Environment.GetEnvironmentVariable("TAGCACHE_PASSWORD") ?? "password",
});

// Store two users, tagged by what they belong to, for one minute.
var minute = TimeSpan.FromMinutes(1);
await cache.SetAsync("demo:user:1", JsonSerializer.Serialize(new { name = "Ada" }), tags: ["demo:users", "demo:team:blue"], ttl: minute);
await cache.SetAsync("demo:user:2", JsonSerializer.Serialize(new { name = "Lin" }), tags: ["demo:users", "demo:team:red"], ttl: minute);

Console.WriteLine(await cache.GetAsync("demo:user:1"));                             // {"name":"Ada"}
Console.WriteLine(string.Join(", ", await cache.KeysByTagAsync("demo:users")));     // demo:user:1, demo:user:2 (order not guaranteed)

// Team blue changed: drop everything that depended on it, in one call.
Console.WriteLine(await cache.InvalidateTagAsync("demo:team:blue"));                // 1
Console.WriteLine(await cache.GetAsync("demo:user:1") ?? "(gone)");                 // (gone)
var lin = await cache.GetEntryAsync("demo:user:2");
Console.WriteLine($"{lin!.Key} [{string.Join(", ", lin.Tags)}] expires in {lin.TtlMs} ms"); // demo:user:2 [demo:users, demo:team:red] expires in 59990 ms

await cache.InvalidateTagAsync("demo:users");
