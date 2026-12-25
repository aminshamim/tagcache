using Microsoft.AspNetCore.Builder;
using Microsoft.AspNetCore.Http;
using Microsoft.AspNetCore.TestHost;
using Microsoft.Extensions.Caching.Distributed;
using Microsoft.Extensions.Configuration;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Diagnostics.HealthChecks;
using TagCache.Client;

namespace TagCache.AspNetCore.Tests;

/// <summary>The ASP.NET Core integration, against a running server.</summary>
public sealed class AspNetCoreTests : IAsyncLifetime
{
    private const string P = "sdktest:dotnet:aspnet:"; // every key and tag these tests touch starts with this
    private const string Tag = P + "entries";
    private static readonly string Url = Environment.GetEnvironmentVariable("TAGCACHE_URL") ?? "http://127.0.0.1:8888";
    private static readonly string Username = Environment.GetEnvironmentVariable("TAGCACHE_USERNAME") ?? "admin";
    private static readonly string Password = Environment.GetEnvironmentVariable("TAGCACHE_PASSWORD") ?? "password";

    private readonly ServiceProvider _services = Services().BuildServiceProvider();

    private TagCacheClient Client => _services.GetRequiredService<TagCacheClient>();

    private IDistributedCache Cache => _services.GetRequiredService<IDistributedCache>();

    private static IServiceCollection Services() => new ServiceCollection()
        .AddTagCache(Configure)
        .AddTagCacheDistributedCache(options =>
        {
            options.KeyPrefix = P;
            options.Tags = [Tag];
        });

    private static void Configure(TagCacheOptions options)
    {
        options.Url = new(Url);
        options.Username = Username;
        options.Password = Password;
    }

    public Task InitializeAsync() => RemoveTestKeysAsync();

    public async Task DisposeAsync()
    {
        await RemoveTestKeysAsync();
        await _services.DisposeAsync();
    }

    private async Task RemoveTestKeysAsync() =>
        await Client.DeleteManyAsync((await Client.SearchAsync(new() { Prefix = P, Limit = 10_000 })).Select(entry => entry.Key));

    [Fact]
    public async Task AddTagCache_registers_one_working_client()
    {
        Assert.Same(Client, _services.GetRequiredService<TagCacheClient>());
        await Client.SetAsync(P + "di", "x");
        Assert.Equal("x", await Client.GetAsync(P + "di"));
    }

    [Fact]
    public async Task AddTagCache_binds_a_configuration_section()
    {
        var configuration = new ConfigurationBuilder().AddInMemoryCollection(new Dictionary<string, string?>
        {
            ["TagCache:Url"] = Url,
            ["TagCache:Username"] = Username,
            ["TagCache:Password"] = Password,
            ["TagCache:Timeout"] = "00:00:03",
        }).Build();
        await using var services = new ServiceCollection().AddTagCache(configuration.GetSection("TagCache")).BuildServiceProvider();

        var options = services.GetRequiredService<Microsoft.Extensions.Options.IOptions<TagCacheOptions>>().Value;
        Assert.Equal((new Uri(Url), Username, TimeSpan.FromSeconds(3)), (options.Url, options.Username, options.Timeout));
        await services.GetRequiredService<TagCacheClient>().SetAsync(P + "bound", "x"); // would be Unauthorized without the bound credentials
    }

    [Fact]
    public async Task Bytes_round_trip_unchanged()
    {
        var everyByte = Enumerable.Range(0, 256).Select(value => (byte)value).ToArray();
        await Cache.SetAsync("bytes", everyByte);
        Assert.Equal(everyByte, await Cache.GetAsync("bytes"));

        await Cache.SetAsync("empty", []);
        Assert.Equal(Array.Empty<byte>(), await Cache.GetAsync("empty"));
        Assert.Null(await Cache.GetAsync("missing"));

        Assert.Equal(Convert.ToBase64String(everyByte), await Client.GetAsync(P + "bytes")); // the documented storage format
    }

    [Fact]
    public async Task Entries_carry_the_key_prefix_and_tags_and_can_be_invalidated_together()
    {
        await Cache.SetStringAsync("one", "1");
        await Cache.SetStringAsync("two", "2");

        var entry = await Client.GetEntryAsync(P + "one");
        Assert.Equal([Tag], entry!.Tags);
        Assert.Null(entry.TtlMs);

        Assert.Equal(2, await Client.InvalidateTagAsync(Tag));
        Assert.Null(await Cache.GetStringAsync("one"));
        Assert.Null(await Cache.GetStringAsync("two"));
    }

    [Fact]
    public async Task Remove_deletes_the_entry()
    {
        await Cache.SetStringAsync("gone", "x");
        await Cache.RemoveAsync("gone");
        Assert.Null(await Cache.GetStringAsync("gone"));
        await Cache.RemoveAsync("gone"); // removing a missing key is not an error
    }

    [Fact]
    public async Task Absolute_expiration_becomes_the_ttl()
    {
        await Cache.SetStringAsync("relative", "x", new DistributedCacheEntryOptions { AbsoluteExpirationRelativeToNow = TimeSpan.FromSeconds(60) });
        Assert.InRange((await Client.GetEntryAsync(P + "relative"))!.TtlMs!.Value, 1, 60_000);

        await Cache.SetStringAsync("absolute", "x", new DistributedCacheEntryOptions { AbsoluteExpiration = DateTimeOffset.UtcNow.AddSeconds(60) });
        Assert.InRange((await Client.GetEntryAsync(P + "absolute"))!.TtlMs!.Value, 1, 60_000);

        await Cache.SetStringAsync("brief", "x", new DistributedCacheEntryOptions { AbsoluteExpirationRelativeToNow = TimeSpan.FromMilliseconds(100) });
        Assert.Equal("x", await Cache.GetStringAsync("brief"));
        await Task.Delay(400);
        Assert.Null(await Cache.GetStringAsync("brief"));

        await Assert.ThrowsAsync<ArgumentOutOfRangeException>(() =>
            Cache.SetStringAsync("past", "x", new DistributedCacheEntryOptions { AbsoluteExpiration = DateTimeOffset.UtcNow.AddSeconds(-1) }));
    }

    [Fact]
    public async Task Sliding_expiration_restarts_on_Get_and_Refresh()
    {
        await Cache.SetStringAsync("sliding", "x", new DistributedCacheEntryOptions { SlidingExpiration = TimeSpan.FromSeconds(2) });
        Assert.Equal([Tag], (await Client.GetEntryAsync(P + "sliding"))!.Tags);

        await Task.Delay(1200);
        Assert.Equal("x", await Cache.GetStringAsync("sliding"));
        await Task.Delay(1200);
        await Cache.RefreshAsync("sliding");
        await Task.Delay(1200); // 3.6 s after it was set: alive only because of the two restarts
        var entry = await Client.GetEntryAsync(P + "sliding");
        Assert.InRange(entry!.TtlMs!.Value, 1, 2000);
        Assert.Equal([Tag], entry.Tags);

        await Task.Delay((int)entry.TtlMs.Value + 300);
        Assert.Null(await Cache.GetStringAsync("sliding"));
        await Cache.RefreshAsync("sliding"); // refreshing a missing key is not an error
    }

    [Fact]
    public async Task Sliding_expiration_never_outlives_the_absolute_expiration()
    {
        var options = new DistributedCacheEntryOptions { SlidingExpiration = TimeSpan.FromSeconds(2), AbsoluteExpirationRelativeToNow = TimeSpan.FromSeconds(3) };
        await Cache.SetStringAsync("capped", "x", options);
        await Task.Delay(1500);
        Assert.Equal("x", await Cache.GetStringAsync("capped"));
        Assert.InRange((await Client.GetEntryAsync(P + "capped"))!.TtlMs!.Value, 1, 1500);
        await Task.Delay(1800); // 3.3 s after it was set, 1.8 s after the last read
        Assert.Null(await Cache.GetStringAsync("capped"));
    }

    [Fact]
    public void Synchronous_methods_work()
    {
        Cache.Set("sync", [1, 2, 3], new() { SlidingExpiration = TimeSpan.FromSeconds(60) });
        Assert.Equal([1, 2, 3], Cache.Get("sync"));
        Cache.Refresh("sync");
        Cache.Remove("sync");
        Assert.Null(Cache.Get("sync"));
    }

    [Fact]
    public async Task Health_check_follows_the_server()
    {
        await using var healthy = Services().AddHealthChecks().AddTagCache().Services.BuildServiceProvider();
        Assert.Equal(HealthStatus.Healthy, (await healthy.GetRequiredService<HealthCheckService>().CheckHealthAsync()).Status);

        await using var unreachable = new ServiceCollection()
            .AddTagCache(options => (options.Url, options.Timeout) = (new("http://127.0.0.1:1"), TimeSpan.FromSeconds(1)))
            .AddHealthChecks().AddTagCache().Services.BuildServiceProvider();
        var report = await unreachable.GetRequiredService<HealthCheckService>().CheckHealthAsync();
        Assert.Equal(HealthStatus.Unhealthy, report.Entries["tagcache"].Status);
    }

    [Fact]
    public async Task Session_state_of_an_AspNetCore_app_lives_in_TagCache()
    {
        var builder = WebApplication.CreateBuilder();
        builder.WebHost.UseTestServer();
        builder.Services.AddTagCache(Configure);
        builder.Services.AddTagCacheDistributedCache(options =>
        {
            options.KeyPrefix = P + "session:";
            options.Tags = [P + "sessions"];
        });
        builder.Services.AddSession();
        await using var app = builder.Build();
        app.UseSession();
        app.MapGet("/visit", (HttpContext context) =>
        {
            var visits = (context.Session.GetInt32("visits") ?? 0) + 1;
            context.Session.SetInt32("visits", visits);
            return visits.ToString();
        });
        app.MapGet("/peek", (HttpContext context) => context.Session.GetInt32("visits")?.ToString() ?? "none");
        await app.StartAsync();
        using var browser = app.GetTestClient();

        using var first = await browser.GetAsync("/visit");
        Assert.Equal("1", await first.Content.ReadAsStringAsync());
        browser.DefaultRequestHeaders.Add("Cookie", first.Headers.GetValues("Set-Cookie").Single().Split(';')[0]);

        Assert.Equal("2", await browser.GetStringAsync("/visit"));
        Assert.Equal("2", await browser.GetStringAsync("/peek")); // unchanged session: read, then Refresh
        Assert.Equal("3", await browser.GetStringAsync("/visit"));

        var session = Assert.Single(await Client.SearchAsync(new() { TagAll = [P + "sessions"] }));
        Assert.StartsWith(P + "session:", session.Key);
        Assert.InRange(session.TtlMs!.Value, 1, (long)TimeSpan.FromMinutes(20).TotalMilliseconds); // the default idle timeout, sliding

        await Client.InvalidateTagAsync(P + "sessions"); // signs everyone out
        Assert.Equal("none", await browser.GetStringAsync("/peek"));
    }
}
