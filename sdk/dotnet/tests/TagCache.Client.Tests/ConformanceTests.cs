using System.Net.Http.Json;
using System.Text.Json;

namespace TagCache.Client.Tests;

/// <summary>The conformance checklist in sdk/README.md, against a running server.</summary>
public sealed class ConformanceTests : IAsyncLifetime
{
    private const string P = "sdktest:dotnet:client:"; // every key and tag these tests touch starts with this
    private static readonly Uri Url = new(Environment.GetEnvironmentVariable("TAGCACHE_URL") ?? "http://127.0.0.1:8888");
    private static readonly string Username = Environment.GetEnvironmentVariable("TAGCACHE_USERNAME") ?? "admin";
    private static readonly string Password = Environment.GetEnvironmentVariable("TAGCACHE_PASSWORD") ?? "password";
    private static readonly TagCacheOptions Unreachable = new() { Url = new("http://127.0.0.1:1"), Timeout = TimeSpan.FromSeconds(1) };

    private readonly TagCacheClient _cache = new(new TagCacheOptions { Url = Url, Username = Username, Password = Password });

    public Task InitializeAsync() => RemoveTestKeysAsync();

    public async Task DisposeAsync()
    {
        await RemoveTestKeysAsync();
        _cache.Dispose();
    }

    private async Task RemoveTestKeysAsync() =>
        await _cache.DeleteManyAsync((await _cache.SearchAsync(new() { Prefix = P, Limit = 10_000 })).Select(entry => entry.Key));

    [Theory]
    [InlineData("hello")]
    [InlineData("42")]
    [InlineData("""{"a":1}""")]
    [InlineData("")]
    [InlineData("línea\n2")]
    public async Task T01_Values_are_returned_unchanged(string value)
    {
        await _cache.SetAsync(P + "v", value);
        Assert.Equal(value, await _cache.GetAsync(P + "v"));
    }

    [Fact]
    public async Task T02_Missing_key()
    {
        Assert.Null(await _cache.GetAsync(P + "missing"));
        Assert.False(await _cache.DeleteAsync(P + "missing"));
    }

    [Fact]
    public async Task T03_Awkward_key()
    {
        const string key = P + "a/b c?d#e=ü%41";
        await _cache.SetAsync(key, "x", tags: [P + "awkward"]);
        Assert.Equal("x", await _cache.GetAsync(key));
        Assert.Equal(key, (await _cache.GetEntryAsync(key))!.Key);
        Assert.Null(await _cache.GetAsync(P + "a")); // "%2F" reached the server escaped, not as a path separator
        Assert.True(await _cache.DeleteAsync(key));
        Assert.Null(await _cache.GetAsync(key));
    }

    [Fact]
    public async Task T04_Add()
    {
        Assert.True(await _cache.AddAsync(P + "once", "first"));
        Assert.False(await _cache.AddAsync(P + "once", "second"));
        Assert.Equal("first", await _cache.GetAsync(P + "once"));
    }

    [Fact]
    public async Task T05_Counters()
    {
        Assert.Equal(1, await _cache.IncrementAsync(P + "n"));
        Assert.Equal(11, await _cache.IncrementAsync(P + "n", 10));
        Assert.Equal(7, await _cache.DecrementAsync(P + "n", 4));
        await _cache.SetAsync(P + "word", "abc");
        await Assert.ThrowsAsync<TagCacheInvalidRequestException>(() => _cache.IncrementAsync(P + "word"));
    }

    [Fact]
    public async Task T05_Counters_replace_tags_and_ttl_only_when_given()
    {
        await _cache.IncrementAsync(P + "n", tags: [P + "counters"], ttl: TimeSpan.FromSeconds(60));
        await _cache.IncrementAsync(P + "n");
        var entry = (await _cache.GetEntryAsync(P + "n"))!;
        Assert.Equal("2", entry.Value);
        Assert.Equal([P + "counters"], entry.Tags);
        Assert.InRange(entry.TtlMs!.Value, 1, 60_000);
    }

    [Fact]
    public async Task T06_Ttl()
    {
        await _cache.SetAsync(P + "ttl", "x", ttl: TimeSpan.FromSeconds(60));
        Assert.InRange((await _cache.GetEntryAsync(P + "ttl"))!.TtlMs!.Value, 1, 60_000);
        await _cache.SetAsync(P + "forever", "x");
        Assert.Null((await _cache.GetEntryAsync(P + "forever"))!.TtlMs);
        await _cache.SetAsync(P + "brief", "x", ttl: TimeSpan.FromMilliseconds(50));
        await Task.Delay(200);
        Assert.Null(await _cache.GetAsync(P + "brief"));
    }

    [Fact]
    public async Task T07_GetEntry()
    {
        await _cache.SetAsync(P + "e", "42", tags: [P + "t1", P + "t2"]);
        var entry = (await _cache.GetEntryAsync(P + "e"))!;
        Assert.Equal(P + "e", entry.Key);
        Assert.Equal("42", entry.Value);
        Assert.Equal([P + "t1", P + "t2"], entry.Tags.Order());
        Assert.True(entry.CreatedMs > 0);
        Assert.Null(await _cache.GetEntryAsync(P + "missing"));
    }

    [Fact]
    public async Task T08_GetMany()
    {
        await _cache.SetAsync(P + "m1", "1");
        await _cache.SetAsync(P + "m2", """{"b":2}""");
        var found = await _cache.GetManyAsync([P + "m1", P + "m2", P + "missing"]);
        Assert.Equal(new Dictionary<string, string> { [P + "m1"] = "1", [P + "m2"] = """{"b":2}""" }, found);
    }

    [Fact]
    public async Task T09_DeleteMany()
    {
        await _cache.SetAsync(P + "d1", "x");
        await _cache.SetAsync(P + "d2", "x");
        Assert.Equal(2, await _cache.DeleteManyAsync([P + "d1", P + "d2", P + "missing"]));
    }

    [Fact]
    public async Task T10_InvalidateTag()
    {
        await _cache.SetAsync(P + "a", "x", tags: [P + "red"]);
        await _cache.SetAsync(P + "b", "x", tags: [P + "red", P + "blue"]);
        await _cache.SetAsync(P + "c", "x", tags: [P + "blue"]);
        Assert.Equal(2, await _cache.InvalidateTagAsync(P + "red"));
        Assert.Equal([P + "c"], (await _cache.GetManyAsync([P + "a", P + "b", P + "c"])).Keys);
    }

    [Fact]
    public async Task T11_InvalidateTags()
    {
        async Task FillAsync()
        {
            await _cache.SetAsync(P + "a", "x", tags: [P + "red"]);
            await _cache.SetAsync(P + "b", "x", tags: [P + "red", P + "blue"]);
            await _cache.SetAsync(P + "c", "x", tags: [P + "green"]);
        }

        await FillAsync();
        Assert.Equal(1, await _cache.InvalidateTagsAsync([P + "red", P + "blue"], TagMatch.All));
        Assert.Equal([P + "a", P + "c"], (await _cache.GetManyAsync([P + "a", P + "b", P + "c"])).Keys.Order());
        await FillAsync();
        Assert.Equal(2, await _cache.InvalidateTagsAsync([P + "red", P + "blue"]));
        Assert.Equal([P + "c"], (await _cache.GetManyAsync([P + "a", P + "b", P + "c"])).Keys);
    }

    [Fact]
    public async Task T12_KeysByTag()
    {
        foreach (var name in new[] { "a", "b", "c" })
        {
            await _cache.SetAsync(P + name, "x", tags: [P + "group"]);
        }

        Assert.Equal([P + "a", P + "b", P + "c"], (await _cache.KeysByTagAsync(P + "group")).Order());
        Assert.Equal(2, (await _cache.KeysByTagAsync(P + "group", limit: 2)).Count);
    }

    [Fact]
    public async Task T13_Search()
    {
        await _cache.SetAsync(P + "s:1", "x", tags: [P + "red"]);
        await _cache.SetAsync(P + "s:2", "x", tags: [P + "red", P + "blue"]);
        await _cache.SetAsync(P + "other", "x", tags: [P + "blue"]);
        async Task<IEnumerable<string>> KeysAsync(TagCacheSearch search) => (await _cache.SearchAsync(search)).Select(entry => entry.Key).Order();

        Assert.Equal([P + "other", P + "s:1", P + "s:2"], await KeysAsync(new() { TagAny = [P + "red", P + "blue"] }));
        Assert.Equal([P + "s:2"], await KeysAsync(new() { TagAll = [P + "red", P + "blue"] }));
        Assert.Equal([P + "s:1", P + "s:2"], await KeysAsync(new() { Prefix = P + "s:" }));
        Assert.Equal([P + "s:1", P + "s:2"], await KeysAsync(new() { Pattern = P + "s:?" }));
        Assert.Single(await _cache.SearchAsync(new() { Prefix = P, Limit = 1 }));
        var found = Assert.Single(await _cache.SearchAsync(new() { TagAll = [P + "red", P + "blue"] }));
        Assert.Null(found.Value);
        Assert.Equal([P + "blue", P + "red"], found.Tags.Order());
    }

    [Fact]
    public async Task T14_Stats()
    {
        await _cache.SetAsync(P + "counted", "x");
        var stats = await _cache.StatsAsync();
        Assert.True(stats.Items >= 1);
        Assert.True(stats.Puts >= 1);
        Assert.InRange(stats.HitRatio, 0.0, 1.0);
        Assert.NotEmpty(stats.EvictionPolicy);
    }

    [Fact]
    public async Task T15_Health()
    {
        Assert.True(await _cache.HealthAsync());
        using var unreachable = new TagCacheClient(Unreachable);
        Assert.False(await unreachable.HealthAsync());
    }

    [Fact]
    public async Task T16_Errors()
    {
        using var wrongPassword = new TagCacheClient(new TagCacheOptions { Url = Url, Username = Username, Password = "wrong-" + Password });
        await Assert.ThrowsAsync<TagCacheUnauthorizedException>(() => wrongPassword.GetAsync(P + "x"));
        using var unreachable = new TagCacheClient(Unreachable);
        await Assert.ThrowsAsync<TagCacheConnectionException>(() => unreachable.GetAsync(P + "x"));
        Assert.Equal("empty_key", (await Assert.ThrowsAsync<TagCacheInvalidRequestException>(() => _cache.GetAsync(""))).Code);
        Assert.True(typeof(TagCacheException).IsAssignableFrom(typeof(TagCacheConnectionException)));
    }

    [Fact]
    public async Task T17_Key_too_long()
    {
        var error = await Assert.ThrowsAsync<TagCacheInvalidRequestException>(() => _cache.SetAsync(P + new string('k', 1025), "x"));
        Assert.Equal("key_too_long", error.Code);
    }

    [Fact]
    public async Task T18_Token()
    {
        using var http = new HttpClient();
        using var login = await http.PostAsJsonAsync(new Uri(Url, "/auth/login"), new { username = Username, password = Password });
        var token = (await login.Content.ReadFromJsonAsync<JsonElement>()).GetProperty("token").GetString();

        using var cache = new TagCacheClient(new TagCacheOptions { Url = Url, Token = token });
        await cache.SetAsync(P + "tok", "x");
        Assert.Equal("x", await cache.GetAsync(P + "tok"));
    }

    [Fact]
    public async Task T19_One_client_is_safe_to_share_between_tasks()
    {
        await Task.WhenAll(Enumerable.Range(0, 50).Select(_ => _cache.IncrementAsync(P + "shared")));
        Assert.Equal("50", await _cache.GetAsync(P + "shared"));
    }
}
