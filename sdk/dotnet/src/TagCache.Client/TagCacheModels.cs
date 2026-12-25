namespace TagCache.Client;

/// <summary>A stored key with its metadata.</summary>
/// <param name="Key">The key name.</param>
/// <param name="Value">The stored value; <c>null</c> in <see cref="TagCacheClient.SearchAsync"/> results.</param>
/// <param name="Tags">The key's tags.</param>
/// <param name="TtlMs">Milliseconds until the key expires; <c>null</c> means it never does.</param>
/// <param name="CreatedMs">When the key was written, as Unix time in milliseconds.</param>
public sealed record TagCacheEntry(string Key, string? Value, IReadOnlyList<string> Tags, long? TtlMs, long? CreatedMs);

/// <summary>Server counters. Fields an older server does not report stay at zero / empty.</summary>
public sealed record TagCacheStats
{
    /// <summary>Reads that found a key.</summary>
    public long Hits { get; init; }

    /// <summary>Reads that found nothing.</summary>
    public long Misses { get; init; }

    /// <summary>Writes.</summary>
    public long Puts { get; init; }

    /// <summary>Keys removed by key or tag invalidation.</summary>
    public long Invalidations { get; init; }

    /// <summary>Keys currently stored.</summary>
    public long Items { get; init; }

    /// <summary>Bytes of stored values.</summary>
    public long Bytes { get; init; }

    /// <summary>Distinct tags currently in use.</summary>
    public long Tags { get; init; }

    /// <summary>Keys evicted to stay under the memory limit.</summary>
    public long Evictions { get; init; }

    /// <summary>Memory in use, in bytes.</summary>
    public long UsedMemory { get; init; }

    /// <summary>Memory limit in bytes; <c>0</c> means unlimited.</summary>
    public long MaxMemory { get; init; }

    /// <summary>Hits divided by all reads, between 0 and 1.</summary>
    public double HitRatio { get; init; }

    /// <summary>What the server evicts when memory is full, e.g. <c>allkeys-lru</c>.</summary>
    public string EvictionPolicy { get; init; } = "";
}

/// <summary>A query for <see cref="TagCacheClient.SearchAsync"/>. Unset properties do not filter.</summary>
public sealed record TagCacheSearch
{
    /// <summary>Keys carrying at least one of these tags.</summary>
    public IReadOnlyCollection<string>? TagAny { get; init; }

    /// <summary>Keys carrying every one of these tags.</summary>
    public IReadOnlyCollection<string>? TagAll { get; init; }

    /// <summary>Keys starting with this text.</summary>
    public string? Prefix { get; init; }

    /// <summary>Keys matching this glob pattern (<c>*</c>, <c>?</c>).</summary>
    public string? Pattern { get; init; }

    /// <summary>At most this many results.</summary>
    public int? Limit { get; init; }
}

/// <summary>Which keys <see cref="TagCacheClient.InvalidateTagsAsync"/> removes.</summary>
public enum TagMatch
{
    /// <summary>Keys carrying at least one of the tags.</summary>
    Any,

    /// <summary>Keys carrying every one of the tags.</summary>
    All,
}
