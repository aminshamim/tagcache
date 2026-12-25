using Microsoft.Extensions.Caching.Distributed;
using Microsoft.Extensions.Configuration;
using Microsoft.Extensions.DependencyInjection.Extensions;
using Microsoft.Extensions.Diagnostics.HealthChecks;
using Microsoft.Extensions.Options;
using TagCache.AspNetCore;
using TagCache.Client;

namespace Microsoft.Extensions.DependencyInjection;

/// <summary>Registers TagCache with dependency injection.</summary>
public static class TagCacheServiceCollectionExtensions
{
    /// <summary>
    /// Name of the <see cref="IHttpClientFactory"/> client the <see cref="TagCacheClient"/> sends through.
    /// Call <c>services.AddHttpClient(HttpClientName)</c> to add handlers (retries, logging) to it.
    /// </summary>
    public const string HttpClientName = "TagCache";

    /// <summary>Registers a singleton <see cref="TagCacheClient"/> configured by <paramref name="configure"/>.</summary>
    public static IServiceCollection AddTagCache(this IServiceCollection services, Action<TagCacheOptions> configure)
    {
        ArgumentNullException.ThrowIfNull(configure);
        services.Configure(configure);

        // A singleton keeps its handler for good, so the factory's handler rotation never
        // happens; recycling pooled connections is what picks up DNS changes instead.
        services.AddHttpClient(HttpClientName)
            .ConfigureHttpClient(http => http.Timeout = Timeout.InfiniteTimeSpan) // TagCacheOptions.Timeout applies
            .ConfigurePrimaryHttpMessageHandler(() => new SocketsHttpHandler { PooledConnectionLifetime = TimeSpan.FromMinutes(2) })
            .SetHandlerLifetime(Timeout.InfiniteTimeSpan);

        services.TryAddSingleton(provider => new TagCacheClient(
            provider.GetRequiredService<IHttpClientFactory>().CreateClient(HttpClientName),
            provider.GetRequiredService<IOptions<TagCacheOptions>>().Value));
        return services;
    }

    /// <summary>
    /// Registers a singleton <see cref="TagCacheClient"/> configured from a configuration section with the keys
    /// <c>Url</c>, <c>Username</c>, <c>Password</c>, <c>Token</c> and <c>Timeout</c> (e.g. <c>"00:00:05"</c>).
    /// </summary>
    public static IServiceCollection AddTagCache(this IServiceCollection services, IConfiguration configuration)
    {
        ArgumentNullException.ThrowIfNull(configuration);
        return services.AddTagCache(configuration.Bind);
    }

    /// <summary>
    /// Registers <see cref="IDistributedCache"/> stored in TagCache, for session state, output caching and
    /// anything else built on it. Needs <c>AddTagCache</c> as well. See <see cref="TagCacheDistributedCache"/>.
    /// </summary>
    public static IServiceCollection AddTagCacheDistributedCache(this IServiceCollection services, Action<TagCacheDistributedCacheOptions>? configure = null)
    {
        services.AddOptions();
        if (configure is not null)
        {
            services.Configure(configure);
        }

        return services.AddSingleton<IDistributedCache, TagCacheDistributedCache>();
    }

    /// <summary>
    /// Adds a health check that passes while the server answers <c>GET /health</c>. That endpoint needs no
    /// credentials, so the check does not prove they are right. Needs <c>AddTagCache</c> as well.
    /// </summary>
    public static IHealthChecksBuilder AddTagCache(this IHealthChecksBuilder builder, string name = "tagcache", HealthStatus? failureStatus = null, IEnumerable<string>? tags = null) =>
        builder.AddCheck<TagCacheHealthCheck>(name, failureStatus, tags ?? []);

    private sealed class TagCacheHealthCheck(TagCacheClient client) : IHealthCheck
    {
        public async Task<HealthCheckResult> CheckHealthAsync(HealthCheckContext context, CancellationToken cancellationToken = default) =>
            await client.HealthAsync(cancellationToken).ConfigureAwait(false)
                ? HealthCheckResult.Healthy()
                : new HealthCheckResult(context.Registration.FailureStatus, "TagCache did not answer GET /health.");
    }
}
