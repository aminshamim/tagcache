namespace TagCache.Client;

/// <summary>How a <see cref="TagCacheClient"/> reaches and authenticates with the server.</summary>
public sealed class TagCacheOptions
{
    /// <summary>Base URL of the server. A trailing <c>/</c> is ignored.</summary>
    public Uri Url { get; set; } = new("http://127.0.0.1:8888");

    /// <summary>With <see cref="Password"/>, sent as HTTP Basic auth on every request.</summary>
    public string? Username { get; set; }

    /// <summary>With <see cref="Username"/>, sent as HTTP Basic auth on every request.</summary>
    public string? Password { get; set; }

    /// <summary>Sent as <c>Authorization: Bearer</c> instead of Basic auth when given.</summary>
    public string? Token { get; set; }

    /// <summary>Time allowed per request, covering connect and read.</summary>
    public TimeSpan Timeout { get; set; } = TimeSpan.FromSeconds(5);
}
