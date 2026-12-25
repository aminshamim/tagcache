using System.Net;

namespace TagCache.Client;

/// <summary>Base class for every error this library raises. A missing key is never an error.</summary>
public class TagCacheException : Exception
{
    /// <summary>Creates the exception.</summary>
    public TagCacheException(string message, Exception? innerException = null)
        : base(message, innerException)
    {
    }
}

/// <summary>The server rejected the credentials (HTTP 401).</summary>
public sealed class TagCacheUnauthorizedException : TagCacheException
{
    /// <summary>Creates the exception.</summary>
    public TagCacheUnauthorizedException()
        : base("The TagCache server rejected the credentials.")
    {
    }
}

/// <summary>The server refused the request, or the key was empty.</summary>
public sealed class TagCacheInvalidRequestException : TagCacheException
{
    /// <summary>Creates the exception.</summary>
    public TagCacheInvalidRequestException(string code)
        : base($"TagCache refused the request: {code}")
    {
        Code = code;
    }

    /// <summary>The server's reason, e.g. <c>key_too_long</c>, <c>value_too_large</c> or <c>out_of_memory</c>.</summary>
    public string Code { get; }
}

/// <summary>The server answered with an unexpected HTTP status.</summary>
public sealed class TagCacheServerException : TagCacheException
{
    /// <summary>Creates the exception.</summary>
    public TagCacheServerException(HttpStatusCode statusCode, string body = "")
        : base(body.Length == 0 ? $"TagCache answered HTTP {(int)statusCode}." : $"TagCache answered HTTP {(int)statusCode}: {Truncate(body)}")
    {
        StatusCode = statusCode;
    }

    /// <summary>The HTTP status the server answered with.</summary>
    public HttpStatusCode StatusCode { get; }

    internal static string Truncate(string text) => text.Length <= 200 ? text : text[..200];
}

/// <summary>Could not reach the server, the request timed out, or the reply was not JSON.</summary>
public sealed class TagCacheConnectionException : TagCacheException
{
    /// <summary>Creates the exception.</summary>
    public TagCacheConnectionException(string message, Exception? innerException = null)
        : base(message, innerException)
    {
    }
}
