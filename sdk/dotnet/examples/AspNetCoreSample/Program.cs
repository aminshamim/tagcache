// Run with a TagCache server on localhost:  dotnet run --project examples/AspNetCoreSample
//   curl localhost:5000/products/1      slow the first time, cached for five minutes after that
//   curl -X DELETE localhost:5000/products      drops every cached product at once
using System.Text.Json;
using TagCache.Client;

var builder = WebApplication.CreateBuilder(args);
builder.Services.AddTagCache(builder.Configuration.GetSection("TagCache")); // see appsettings.json
builder.Services.AddHealthChecks().AddTagCache();

var app = builder.Build();
app.MapHealthChecks("/healthz");

app.MapGet("/products/{id:int}", async (int id, TagCacheClient cache, HttpContext context) =>
{
    var key = $"demo:product:{id}";
    var json = await cache.GetAsync(key);
    context.Response.Headers["X-Cache"] = json is null ? "MISS" : "HIT";
    if (json is null)
    {
        await Task.Delay(500); // stands in for a slow database query
        json = JsonSerializer.Serialize(new { id, name = $"Product {id}", loadedAt = DateTimeOffset.UtcNow });
        await cache.SetAsync(key, json, tags: ["demo:products"], ttl: TimeSpan.FromMinutes(5));
    }

    return Results.Content(json, "application/json");
});

app.MapDelete("/products", async (TagCacheClient cache) =>
    Results.Ok(new { removed = await cache.InvalidateTagAsync("demo:products") }));

app.Run();
