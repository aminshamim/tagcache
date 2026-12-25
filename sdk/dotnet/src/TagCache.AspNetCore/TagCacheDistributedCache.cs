using System.Globalization;
using Microsoft.Extensions.Caching.Distributed;
using Microsoft.Extensions.Options;
using TagCache.Client;

namespace TagCache.AspNetCore;

/// <summary>Options for <see cref="TagCacheDistributedCache"/>.</summary>
public sealed class TagCacheDistributedCacheOptions
{
    /// <summary>Put in front of every key, e.g. <c>"myapp:"</c>, to keep this application's entries apart.</summary>
    public string KeyPrefix { get; set; } = "";

    /// <summary>
    /// Tags put on every entry, so one <see cref="TagCacheClient.InvalidateTagAsync"/> removes
    /// everything this application stored through <see cref="IDistributedCache"/>.
    /// </summary>
    public IList<string> Tags { get; set; } = [];
}

/// <summary>
/// <see cref="IDistributedCache"/> stored in TagCache.
/// <para>
/// TagCache values are strings, so the bytes are stored Base64-encoded. An entry with a sliding expiration is
/// stored as <c>&lt;sliding ms&gt;:&lt;absolute deadline as Unix ms, or 0&gt;:&lt;Base64&gt;</c>.
/// </para>
/// <para>
/// Absolute expirations become the key's ttl. TagCache cannot extend a ttl in place, so a sliding expiration
/// is honoured by writing the entry again with a fresh ttl on every <c>Get</c> and <c>Refresh</c>: reading a
/// sliding entry costs two requests, and a write landing between the two can be undone by the rewrite.
/// </para>
/// <para>The synchronous methods block on the asynchronous ones; prefer the <c>Async</c> methods.</para>
/// </summary>
public sealed class TagCacheDistributedCache : IDistributedCache
{
    private readonly TagCacheClient _client;
    private readonly string _prefix;
    private readonly string[] _tags;

    /// <summary>Creates the cache on <paramref name="client"/>.</summary>
    public TagCacheDistributedCache(TagCacheClient client, IOptions<TagCacheDistributedCacheOptions> options)
    {
        ArgumentNullException.ThrowIfNull(client);
        ArgumentNullException.ThrowIfNull(options);
        _client = client;
        _prefix = options.Value.KeyPrefix;
        _tags = [.. options.Value.Tags];
    }

    /// <inheritdoc />
    public byte[]? Get(string key) => GetAsync(key).GetAwaiter().GetResult();

    /// <inheritdoc />
    public async Task<byte[]?> GetAsync(string key, CancellationToken token = default) =>
        await ReadAsync(key, token).ConfigureAwait(false) is { } payload ? Convert.FromBase64String(payload) : null;

    /// <inheritdoc />
    public void Set(string key, byte[] value, DistributedCacheEntryOptions options) => SetAsync(key, value, options).GetAwaiter().GetResult();

    /// <inheritdoc />
    public Task SetAsync(string key, byte[] value, DistributedCacheEntryOptions options, CancellationToken token = default)
    {
        ArgumentNullException.ThrowIfNull(key);
        ArgumentNullException.ThrowIfNull(value);
        ArgumentNullException.ThrowIfNull(options);

        var now = DateTimeOffset.UtcNow;
        var deadline = options.AbsoluteExpirationRelativeToNow is { } relative ? now + relative : options.AbsoluteExpiration;
        if (deadline <= now)
        {
            throw new ArgumentOutOfRangeException(nameof(options), "The absolute expiration must be in the future.");
        }

        var stored = Convert.ToBase64String(value);
        if (options.SlidingExpiration is { } sliding)
        {
            stored = string.Create(CultureInfo.InvariantCulture, $"{(long)sliding.TotalMilliseconds}:{deadline?.ToUnixTimeMilliseconds() ?? 0}:{stored}");
        }

        return _client.SetAsync(_prefix + key, stored, _tags, Lifetime(options.SlidingExpiration, deadline, now), token);
    }

    /// <inheritdoc />
    public void Refresh(string key) => RefreshAsync(key).GetAwaiter().GetResult();

    /// <inheritdoc />
    public Task RefreshAsync(string key, CancellationToken token = default) => ReadAsync(key, token);

    /// <inheritdoc />
    public void Remove(string key) => RemoveAsync(key).GetAwaiter().GetResult();

    /// <inheritdoc />
    public Task RemoveAsync(string key, CancellationToken token = default)
    {
        ArgumentNullException.ThrowIfNull(key);
        return _client.DeleteAsync(_prefix + key, token);
    }

    /// <summary>The Base64 payload under <paramref name="key"/>, restarting its sliding expiration if it has one.</summary>
    private async Task<string?> ReadAsync(string key, CancellationToken token)
    {
        ArgumentNullException.ThrowIfNull(key);
        var stored = await _client.GetAsync(_prefix + key, token).ConfigureAwait(false);
        if (stored?.Split(':', 3) is not [var slidingMs, var deadlineMs, var payload])
        {
            return stored; // no sliding expiration: the ttl set when it was written stands
        }

        var sliding = TimeSpan.FromMilliseconds(long.Parse(slidingMs, CultureInfo.InvariantCulture));
        DateTimeOffset? deadline = long.Parse(deadlineMs, CultureInfo.InvariantCulture) is > 0 and var ms ? DateTimeOffset.FromUnixTimeMilliseconds(ms) : null;
        var now = DateTimeOffset.UtcNow;
        if (deadline <= now)
        {
            return null;
        }

        await _client.SetAsync(_prefix + key, stored, _tags, Lifetime(sliding, deadline, now), token).ConfigureAwait(false);
        return payload;
    }

    /// <summary>The ttl to store with: the sliding window, cut short by the absolute deadline.</summary>
    private static TimeSpan? Lifetime(TimeSpan? sliding, DateTimeOffset? deadline, DateTimeOffset now)
    {
        var remaining = deadline - now;
        return sliding < remaining || remaining is null ? sliding : remaining;
    }
}
