using System.Net;
using System.Text;

namespace TagCache.Client.Tests;

/// <summary>What goes on the wire and how replies map to exceptions, without a server.</summary>
public sealed class RequestTests
{
    /// <summary>Answers every request with one canned reply and remembers what was sent.</summary>
    private sealed class Stub(HttpStatusCode status = HttpStatusCode.OK, string reply = "{}", TimeSpan delay = default) : HttpMessageHandler
    {
        public HttpRequestMessage? Request { get; private set; }

        public string? Body { get; private set; }

        public bool Disposed { get; private set; }

        public TagCacheClient Client(TagCacheOptions? options = null) => new(new HttpClient(this), options ?? new());

        protected override async Task<HttpResponseMessage> SendAsync(HttpRequestMessage request, CancellationToken cancellationToken)
        {
            Request = request;
            Body = request.Content is null ? null : await request.Content.ReadAsStringAsync(cancellationToken);
            await Task.Delay(delay, cancellationToken);
            return new(status) { Content = new StringContent(reply, Encoding.UTF8) };
        }

        protected override void Dispose(bool disposing) => Disposed = true;
    }

    [Theory]
    [InlineData("a/b c?d#e=ü%41", "/get/a%2Fb%20c%3Fd%23e%3D%C3%BC%2541")]
    [InlineData("..", "/get/..")]
    public async Task Keys_are_sent_as_one_escaped_path_segment(string key, string path)
    {
        var stub = new Stub();
        await stub.Client().GetAsync(key);
        Assert.Equal(path, stub.Request!.RequestUri!.PathAndQuery);
        Assert.Equal("http://127.0.0.1:8888" + path, stub.Request.RequestUri.AbsoluteUri);
    }

    [Fact]
    public async Task Trailing_slash_and_path_of_the_base_url_are_respected()
    {
        var stub = new Stub();
        await stub.Client(new() { Url = new("http://cache.test:9000/tagcache/") }).GetEntryAsync("k");
        Assert.Equal("http://cache.test:9000/tagcache/keys/k?raw=true", stub.Request!.RequestUri!.AbsoluteUri);
    }

    [Fact]
    public async Task Tag_and_limit_are_sent_as_query()
    {
        var stub = new Stub();
        await stub.Client().KeysByTagAsync("a b&c", limit: 5);
        Assert.Equal("/keys-by-tag?tag=a%20b%26c&limit=5", stub.Request!.RequestUri!.PathAndQuery);
    }

    [Theory]
    [InlineData(0.0001, 1)] // rounded up to at least 1 ms
    [InlineData(1.5, 2)]
    [InlineData(60_000, 60_000)]
    public async Task Ttl_is_sent_as_whole_milliseconds_rounded_up(double milliseconds, long sent)
    {
        var stub = new Stub();
        await stub.Client().SetAsync("k", "v", ttl: TimeSpan.FromMilliseconds(milliseconds));
        Assert.Equal($$"""{"key":"k","value":"v","tags":[],"ttl_ms":{{sent}}}""", stub.Body);
    }

    [Fact]
    public async Task Optional_fields_are_left_out()
    {
        var stub = new Stub(reply: """{"value":3,"keys":[]}""");
        var cache = stub.Client();

        await cache.SetAsync("k", "42");
        Assert.Equal("""{"key":"k","value":"42","tags":[]}""", stub.Body);

        await cache.IncrementAsync("k", 2);
        Assert.Equal("""{"key":"k","by":2}""", stub.Body);

        await cache.DecrementAsync("k", tags: ["t"], ttl: TimeSpan.FromSeconds(1));
        Assert.Equal("""{"key":"k","by":1,"tags":["t"],"ttl_ms":1000}""", stub.Body);

        await cache.SearchAsync(new() { Prefix = "user:" });
        Assert.Equal("""{"q":"user:"}""", stub.Body);

        await cache.FlushAsync();
        Assert.Null(stub.Body);
    }

    [Fact]
    public async Task Token_is_sent_instead_of_basic_auth()
    {
        var stub = new Stub();
        await stub.Client().GetAsync("k");
        Assert.Null(stub.Request!.Headers.Authorization);

        await stub.Client(new() { Username = "admin", Password = "pässword" }).GetAsync("k");
        Assert.Equal("Basic " + Convert.ToBase64String(Encoding.UTF8.GetBytes("admin:pässword")), stub.Request!.Headers.Authorization!.ToString());

        await stub.Client(new() { Username = "admin", Password = "password", Token = "abc" }).GetAsync("k");
        Assert.Equal("Bearer abc", stub.Request!.Headers.Authorization!.ToString());
    }

    [Fact]
    public async Task Replies_map_to_the_contract_error_kinds()
    {
        await Assert.ThrowsAsync<TagCacheUnauthorizedException>(() => new Stub(HttpStatusCode.Unauthorized, "nope").Client().GetAsync("k"));

        var invalid = await Assert.ThrowsAsync<TagCacheInvalidRequestException>(() => new Stub(HttpStatusCode.BadRequest, """{"error":"value_too_large"}""").Client().GetAsync("k"));
        Assert.Equal("value_too_large", invalid.Code);

        invalid = await Assert.ThrowsAsync<TagCacheInvalidRequestException>(() => new Stub(reply: """{"ok":false,"error":"value is not an integer"}""").Client().IncrementAsync("k"));
        Assert.Equal("value is not an integer", invalid.Code);

        var server = await Assert.ThrowsAsync<TagCacheServerException>(() => new Stub(HttpStatusCode.ServiceUnavailable, "busy").Client().GetAsync("k"));
        Assert.Equal(HttpStatusCode.ServiceUnavailable, server.StatusCode);
        Assert.Contains("busy", server.Message);

        await Assert.ThrowsAsync<TagCacheConnectionException>(() => new Stub(reply: "<html>not tagcache</html>").Client().GetAsync("k"));
    }

    [Fact]
    public async Task Missing_and_unknown_reply_fields_are_tolerated()
    {
        var cache = new Stub(reply: """{"hits":7,"future_field":[1],"count":null,"keys":null}""").Client();
        Assert.Equal(new TagCacheStats { Hits = 7 }, await cache.StatsAsync());
        Assert.Equal(0, await cache.InvalidateTagAsync("t"));
        Assert.Empty(await cache.KeysByTagAsync("t"));
        Assert.Null(await cache.GetAsync("k"));
    }

    [Fact]
    public async Task Timeout_is_a_connection_error_but_cancellation_by_the_caller_is_not()
    {
        var slow = new Stub(delay: TimeSpan.FromSeconds(30));
        await Assert.ThrowsAsync<TagCacheConnectionException>(() => slow.Client(new() { Timeout = TimeSpan.FromMilliseconds(50) }).GetAsync("k"));
        Assert.False(await slow.Client(new() { Timeout = TimeSpan.FromMilliseconds(50) }).HealthAsync());

        using var cancelled = new CancellationTokenSource(TimeSpan.FromMilliseconds(50));
        await Assert.ThrowsAnyAsync<OperationCanceledException>(() => slow.Client().GetAsync("k", cancelled.Token));
    }

    [Fact]
    public async Task Bad_arguments_fail_before_anything_is_sent()
    {
        var stub = new Stub();
        var cache = stub.Client();
        foreach (var call in new Func<Task>[]
        {
            () => cache.SetAsync("", "v"), () => cache.AddAsync("", "v"), () => cache.GetAsync(""), () => cache.GetEntryAsync(""),
            () => cache.DeleteAsync(""), () => cache.IncrementAsync(""), () => cache.DecrementAsync(""),
        })
        {
            Assert.Equal("empty_key", (await Assert.ThrowsAsync<TagCacheInvalidRequestException>(call)).Code);
        }

        await Assert.ThrowsAsync<ArgumentNullException>(() => cache.SetAsync("k", null!));
        await Assert.ThrowsAsync<ArgumentOutOfRangeException>(() => cache.InvalidateTagsAsync(["t"], (TagMatch)7));
        Assert.Null(stub.Request);
        Assert.Throws<ArgumentException>(() => new TagCacheClient(new TagCacheOptions { Url = new("ftp://host") }));
        Assert.Throws<ArgumentException>(() => new TagCacheClient(new TagCacheOptions { Url = new("/relative", UriKind.Relative) }));
    }

    [Fact]
    public void Dispose_leaves_a_supplied_HttpClient_alone()
    {
        var stub = new Stub();
        stub.Client().Dispose();
        Assert.False(stub.Disposed);
    }
}
