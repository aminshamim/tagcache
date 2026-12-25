using System.Globalization;
using System.Net;
using System.Net.Http.Headers;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace TagCache.Client;

/// <summary>
/// A connection to one TagCache server. Thread-safe: create one and share it.
/// Values are strings and are stored and returned unchanged; serialising objects is the caller's job.
/// </summary>
public sealed class TagCacheClient : IDisposable
{
    // Paths are percent-encoded here, so Uri must send them as written: canonicalising
    // would turn the key ".." into a parent-directory step and hit another route.
    private static readonly UriCreationOptions AsWritten = new() { DangerousDisablePathAndQueryCanonicalization = true };
    private static readonly MediaTypeWithQualityHeaderValue Json = new("application/json");

    private readonly HttpClient _http;
    private readonly bool _ownsHttp;
    private readonly string _baseUrl;
    private readonly TimeSpan _timeout;
    private readonly AuthenticationHeaderValue? _authorization;

    /// <summary>Creates a client with its own connection pool. Does not contact the server.</summary>
    public TagCacheClient(TagCacheOptions options)
        : this(new HttpClient { Timeout = Timeout.InfiniteTimeSpan }, options, ownsHttp: true)
    {
    }

    /// <summary>
    /// Creates a client on an <see cref="HttpClient"/> the caller owns, e.g. one from <c>IHttpClientFactory</c>.
    /// Only its handler pipeline is used: URL, credentials and timeout come from <paramref name="options"/>.
    /// </summary>
    public TagCacheClient(HttpClient httpClient, TagCacheOptions options)
        : this(httpClient, options, ownsHttp: false)
    {
    }

    private TagCacheClient(HttpClient httpClient, TagCacheOptions options, bool ownsHttp)
    {
        ArgumentNullException.ThrowIfNull(httpClient);
        ArgumentNullException.ThrowIfNull(options);
        if (options.Url is not { IsAbsoluteUri: true, Scheme: "http" or "https" })
        {
            throw new ArgumentException($"Url must look like http://host:port, got '{options.Url}'.", nameof(options));
        }

        _http = httpClient;
        _ownsHttp = ownsHttp;
        _baseUrl = options.Url.GetLeftPart(UriPartial.Path).TrimEnd('/');
        _timeout = options.Timeout;
        if (!string.IsNullOrEmpty(options.Token))
        {
            _authorization = new("Bearer", options.Token);
        }
        else if (options.Username is not null && options.Password is not null)
        {
            var credentials = Encoding.UTF8.GetBytes($"{options.Username}:{options.Password}");
            _authorization = new("Basic", Convert.ToBase64String(credentials));
        }
    }

    // ---- writing ----------------------------------------------------------------------

    /// <summary>Stores <paramref name="value"/> under <paramref name="key"/>, replacing what was there.</summary>
    /// <param name="key">The key name.</param>
    /// <param name="value">The value, stored byte-for-byte.</param>
    /// <param name="tags">Tags for the key; <c>null</c> means none.</param>
    /// <param name="ttl">How long the key lives, rounded up to whole milliseconds; <c>null</c> uses the server default (normally: forever).</param>
    /// <param name="cancellationToken">Cancels the request.</param>
    public async Task SetAsync(string key, string value, IEnumerable<string>? tags = null, TimeSpan? ttl = null, CancellationToken cancellationToken = default) =>
        await PostAsync("/put", WriteBody(key, value, tags, ttl), cancellationToken).ConfigureAwait(false);

    /// <summary>Stores <paramref name="value"/> only if <paramref name="key"/> does not exist. <c>true</c> if it was stored.</summary>
    /// <inheritdoc cref="SetAsync" path="/param"/>
    public async Task<bool> AddAsync(string key, string value, IEnumerable<string>? tags = null, TimeSpan? ttl = null, CancellationToken cancellationToken = default) =>
        IsTrue(await PostAsync("/add", WriteBody(key, value, tags, ttl), cancellationToken).ConfigureAwait(false), "added");

    /// <summary>Adds <paramref name="by"/> to a counter (created at <paramref name="by"/> if missing) and returns the new value.</summary>
    /// <param name="key">The key name.</param>
    /// <param name="by">The amount to add.</param>
    /// <param name="tags">When given, replaces the key's tags.</param>
    /// <param name="ttl">When given, replaces the key's lifetime.</param>
    /// <param name="cancellationToken">Cancels the request.</param>
    /// <exception cref="TagCacheInvalidRequestException">The stored value is not an integer.</exception>
    public Task<long> IncrementAsync(string key, long by = 1, IEnumerable<string>? tags = null, TimeSpan? ttl = null, CancellationToken cancellationToken = default) =>
        CountAsync("/incr", key, by, tags, ttl, cancellationToken);

    /// <summary>Subtracts <paramref name="by"/> from a counter and returns the new value.</summary>
    /// <inheritdoc cref="IncrementAsync" path="/param"/>
    /// <exception cref="TagCacheInvalidRequestException">The stored value is not an integer.</exception>
    public Task<long> DecrementAsync(string key, long by = 1, IEnumerable<string>? tags = null, TimeSpan? ttl = null, CancellationToken cancellationToken = default) =>
        CountAsync("/decr", key, by, tags, ttl, cancellationToken);

    // ---- reading ----------------------------------------------------------------------

    /// <summary>The value stored under <paramref name="key"/>, or <c>null</c>.</summary>
    public async Task<string?> GetAsync(string key, CancellationToken cancellationToken = default) =>
        Text(await SendAsync(HttpMethod.Get, "/get/" + Segment(key), null, cancellationToken).ConfigureAwait(false), "value");

    /// <summary>The value with its tags, remaining lifetime and creation time, or <c>null</c>.</summary>
    public async Task<TagCacheEntry?> GetEntryAsync(string key, CancellationToken cancellationToken = default)
    {
        var data = await SendAsync(HttpMethod.Get, "/keys/" + Segment(key) + "?raw=true", null, cancellationToken).ConfigureAwait(false);
        return Text(data, "error") == "not_found" ? null : Entry(data);
    }

    /// <summary>Values for the keys that exist; missing keys are left out.</summary>
    public async Task<IReadOnlyDictionary<string, string>> GetManyAsync(IEnumerable<string> keys, CancellationToken cancellationToken = default)
    {
        var body = new JsonObject { ["keys"] = Strings(keys), ["raw"] = true };
        var data = await PostAsync("/keys/bulk/get", body, cancellationToken).ConfigureAwait(false);
        var found = new Dictionary<string, string>();
        foreach (var item in Items(data, "items"))
        {
            if (Text(item, "key") is { } key && Text(item, "value") is { } value)
            {
                found[key] = value;
            }
        }

        return found;
    }

    /// <summary>Names of the keys carrying <paramref name="tag"/>, at most <paramref name="limit"/> of them when given.</summary>
    public async Task<IReadOnlyList<string>> KeysByTagAsync(string tag, int? limit = null, CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(tag);
        var path = "/keys-by-tag?tag=" + Uri.EscapeDataString(tag);
        if (limit is { } max)
        {
            path += "&limit=" + max.ToString(CultureInfo.InvariantCulture);
        }

        var data = await SendAsync(HttpMethod.Get, path, null, cancellationToken).ConfigureAwait(false);
        return Items(data, "keys").Select(key => key.GetString()!).ToArray();
    }

    /// <summary>Finds keys by tags, key prefix or glob pattern. Entries come back without values.</summary>
    public async Task<IReadOnlyList<TagCacheEntry>> SearchAsync(TagCacheSearch search, CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(search);
        var body = new JsonObject();
        if (search.TagAny is not null)
        {
            body["tag_any"] = Strings(search.TagAny);
        }

        if (search.TagAll is not null)
        {
            body["tag_all"] = Strings(search.TagAll);
        }

        if (search.Prefix is not null)
        {
            body["q"] = search.Prefix;
        }

        if (search.Pattern is not null)
        {
            body["pattern"] = search.Pattern;
        }

        if (search.Limit is not null)
        {
            body["limit"] = search.Limit;
        }

        var data = await PostAsync("/search", body, cancellationToken).ConfigureAwait(false);
        return Items(data, "keys").Select(Entry).ToArray();
    }

    // ---- removing ---------------------------------------------------------------------

    /// <summary>Removes one key. <c>true</c> if it existed.</summary>
    public async Task<bool> DeleteAsync(string key, CancellationToken cancellationToken = default)
    {
        var body = new JsonObject { ["key"] = CheckKey(key) };
        return IsTrue(await PostAsync("/invalidate-key", body, cancellationToken).ConfigureAwait(false), "success");
    }

    /// <summary>Removes several keys. Returns how many existed.</summary>
    public Task<int> DeleteManyAsync(IEnumerable<string> keys, CancellationToken cancellationToken = default) =>
        RemovedAsync("/invalidate/keys", new JsonObject { ["keys"] = Strings(keys) }, cancellationToken);

    /// <summary>Removes every key carrying <paramref name="tag"/>. Returns how many were removed.</summary>
    public Task<int> InvalidateTagAsync(string tag, CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(tag);
        return RemovedAsync("/invalidate-tag", new JsonObject { ["tag"] = tag }, cancellationToken);
    }

    /// <summary>
    /// Removes keys carrying any of <paramref name="tags"/> (<see cref="TagMatch.Any"/>) or all of them
    /// (<see cref="TagMatch.All"/>). Returns how many were removed.
    /// </summary>
    public Task<int> InvalidateTagsAsync(IEnumerable<string> tags, TagMatch match = TagMatch.Any, CancellationToken cancellationToken = default)
    {
        var mode = match switch
        {
            TagMatch.Any => "any",
            TagMatch.All => "all",
            _ => throw new ArgumentOutOfRangeException(nameof(match)),
        };
        return RemovedAsync("/invalidate/tags", new JsonObject { ["tags"] = Strings(tags), ["mode"] = mode }, cancellationToken);
    }

    /// <summary>Removes everything on the server. Returns how many keys were removed.</summary>
    public Task<int> FlushAsync(CancellationToken cancellationToken = default) =>
        RemovedAsync("/flush", null, cancellationToken);

    // ---- server -----------------------------------------------------------------------

    /// <summary>Hit/miss counters, item count and memory figures.</summary>
    public async Task<TagCacheStats> StatsAsync(CancellationToken cancellationToken = default)
    {
        var data = await SendAsync(HttpMethod.Get, "/stats", null, cancellationToken).ConfigureAwait(false);
        return new()
        {
            Hits = Number(data, "hits") ?? 0,
            Misses = Number(data, "misses") ?? 0,
            Puts = Number(data, "puts") ?? 0,
            Invalidations = Number(data, "invalidations") ?? 0,
            Items = Number(data, "items") ?? 0,
            Bytes = Number(data, "bytes") ?? 0,
            Tags = Number(data, "tags") ?? 0,
            Evictions = Number(data, "evictions") ?? 0,
            UsedMemory = Number(data, "used_memory") ?? 0,
            MaxMemory = Number(data, "max_memory") ?? 0,
            HitRatio = data.TryGetProperty("hit_ratio", out var ratio) && ratio.ValueKind == JsonValueKind.Number ? ratio.GetDouble() : 0,
            EvictionPolicy = Text(data, "eviction_policy") ?? "",
        };
    }

    /// <summary><c>true</c> if the server is up. An unreachable server gives <c>false</c>, not an exception.</summary>
    public async Task<bool> HealthAsync(CancellationToken cancellationToken = default)
    {
        try
        {
            return Text(await SendAsync(HttpMethod.Get, "/health", null, cancellationToken).ConfigureAwait(false), "status") == "ok";
        }
        catch (TagCacheException)
        {
            return false;
        }
    }

    /// <summary>Closes the connection pool, unless the <see cref="HttpClient"/> was supplied by the caller.</summary>
    public void Dispose()
    {
        if (_ownsHttp)
        {
            _http.Dispose();
        }
    }

    // ---- plumbing ---------------------------------------------------------------------

    private async Task<long> CountAsync(string path, string key, long by, IEnumerable<string>? tags, TimeSpan? ttl, CancellationToken cancellationToken)
    {
        // Tags and ttl are only sent when given: when present they replace the key's tags and lifetime.
        var body = new JsonObject { ["key"] = CheckKey(key), ["by"] = by };
        if (tags is not null)
        {
            body["tags"] = Strings(tags);
        }

        if (ttl is { } lifetime)
        {
            body["ttl_ms"] = TtlMs(lifetime);
        }

        var data = await PostAsync(path, body, cancellationToken).ConfigureAwait(false);
        return Number(data, "value") ?? throw new TagCacheConnectionException($"No integer 'value' in the reply from {path}.");
    }

    private async Task<int> RemovedAsync(string path, JsonObject? body, CancellationToken cancellationToken) =>
        (int)(Number(await PostAsync(path, body, cancellationToken).ConfigureAwait(false), "count") ?? 0);

    private Task<JsonElement> PostAsync(string path, JsonObject? body, CancellationToken cancellationToken) =>
        SendAsync(HttpMethod.Post, path, body, cancellationToken);

    /// <summary>Sends one request and maps the reply onto the contract's error kinds.</summary>
    private async Task<JsonElement> SendAsync(HttpMethod method, string path, JsonObject? body, CancellationToken cancellationToken)
    {
        using var request = new HttpRequestMessage(method, new Uri(_baseUrl + path, AsWritten));
        request.Headers.Accept.Add(Json);
        request.Headers.Authorization = _authorization;
        if (body is not null)
        {
            request.Content = new StringContent(body.ToJsonString(), Encoding.UTF8, "application/json");
        }

        using var timeout = CancellationTokenSource.CreateLinkedTokenSource(cancellationToken);
        timeout.CancelAfter(_timeout);
        HttpStatusCode status;
        string text;
        try
        {
            using var response = await _http.SendAsync(request, timeout.Token).ConfigureAwait(false);
            status = response.StatusCode;
            text = await response.Content.ReadAsStringAsync(timeout.Token).ConfigureAwait(false);
        }
        catch (OperationCanceledException error) when (!cancellationToken.IsCancellationRequested)
        {
            throw new TagCacheConnectionException($"TagCache at {_baseUrl} did not answer in time.", error);
        }
        catch (Exception error) when (error is HttpRequestException or IOException)
        {
            throw new TagCacheConnectionException($"Cannot reach TagCache at {_baseUrl}: {error.Message}", error);
        }

        if (status == HttpStatusCode.Unauthorized)
        {
            throw new TagCacheUnauthorizedException();
        }

        var success = (int)status is >= 200 and < 300;
        if (!TryParseObject(text, out var data))
        {
            throw success
                ? new TagCacheConnectionException($"Expected a JSON object from {path}, got: {TagCacheServerException.Truncate(text)}")
                : new TagCacheServerException(status, text);
        }

        if (status == HttpStatusCode.BadRequest || (success && data.TryGetProperty("ok", out var ok) && ok.ValueKind == JsonValueKind.False))
        {
            throw new TagCacheInvalidRequestException(Text(data, "error") ?? "invalid_request");
        }

        return success ? data : throw new TagCacheServerException(status, text);
    }

    private static bool TryParseObject(string text, out JsonElement data)
    {
        try
        {
            using var document = JsonDocument.Parse(text.Length == 0 ? "{}" : text);
            data = document.RootElement.Clone();
            return data.ValueKind == JsonValueKind.Object;
        }
        catch (JsonException)
        {
            data = default;
            return false;
        }
    }

    private static JsonObject WriteBody(string key, string value, IEnumerable<string>? tags, TimeSpan? ttl)
    {
        ArgumentNullException.ThrowIfNull(value);
        var body = new JsonObject { ["key"] = CheckKey(key), ["value"] = value, ["tags"] = Strings(tags ?? []) };
        if (ttl is { } lifetime)
        {
            body["ttl_ms"] = TtlMs(lifetime);
        }

        return body;
    }

    /// <summary>An empty key cannot be checked by the server: an empty path segment hits a different route.</summary>
    private static string CheckKey(string key)
    {
        ArgumentNullException.ThrowIfNull(key);
        return key.Length == 0 ? throw new TagCacheInvalidRequestException("empty_key") : key;
    }

    /// <summary><paramref name="key"/> percent-encoded as a single URL path segment.</summary>
    private static string Segment(string key) => Uri.EscapeDataString(CheckKey(key));

    /// <summary>Whole milliseconds, rounded up to at least 1.</summary>
    private static long TtlMs(TimeSpan ttl) => Math.Max(1, (long)Math.Ceiling(ttl.TotalMilliseconds));

    private static JsonArray Strings(IEnumerable<string> items)
    {
        ArgumentNullException.ThrowIfNull(items);
        var array = new JsonArray();
        foreach (var item in items)
        {
            array.Add((JsonNode?)item);
        }

        return array;
    }

    private static TagCacheEntry Entry(JsonElement data) => new(
        Text(data, "key") ?? "",
        Text(data, "value"),
        Items(data, "tags").Select(tag => tag.GetString()!).ToArray(),
        Number(data, "ttl_ms"),
        Number(data, "created_ms"));

    private static string? Text(JsonElement data, string name) =>
        data.TryGetProperty(name, out var value) && value.ValueKind == JsonValueKind.String ? value.GetString() : null;

    private static long? Number(JsonElement data, string name) =>
        data.TryGetProperty(name, out var value) && value.ValueKind == JsonValueKind.Number && value.TryGetInt64(out var number) ? number : null;

    private static bool IsTrue(JsonElement data, string name) =>
        data.TryGetProperty(name, out var value) && value.ValueKind == JsonValueKind.True;

    /// <summary>The array at <paramref name="name"/>; missing or null is empty.</summary>
    private static IEnumerable<JsonElement> Items(JsonElement data, string name) =>
        data.TryGetProperty(name, out var value) && value.ValueKind == JsonValueKind.Array ? value.EnumerateArray() : [];
}
