# TagCache PHP SDK

A high-performance PHP SDK for TagCache with support for both HTTP and TCP transports. Built for production environments with automatic credential loading, connection pooling, and comprehensive error handling.

[![PHP Version](https://img.shields.io/badge/php-%3E%3D8.1-blue.svg)](https://php.net/)
[![Test Coverage](https://img.shields.io/badge/coverage-97%25-green.svg)](phpunit.xml)
[![License](https://img.shields.io/badge/license-MIT-green.svg)](LICENSE)

## Features

- ✅ **Dual Transport Support**: HTTP (REST API) and TCP (binary protocol) 
- ✅ **Auto-Discovery**: Credentials from environment variables (or a legacy `credential.txt` file if one exists)
- ✅ **Connection Pooling**: Optimized TCP connection management
- ✅ **Authentication**: Bearer token and Basic auth support
- ✅ **Framework Ready**: Laravel, Symfony, CakePHP integrations
- ✅ **Production Tested**: Comprehensive test suite with 97%+ coverage
- ✅ **High Performance**: 2000+ ops/sec on modern hardware
- ✅ **PSR-4 Compatible**: Clean autoloading and namespacing

## Installation

Not on Packagist yet. Until it is, add the repository as a Composer `path` or `vcs` repository.

Once published:

```bash
composer require tagcache/sdk
```

## Quick Start

```php
<?php
use TagCache\Client;

$cache = Client::connect('http://127.0.0.1:8888', username: 'admin', password: 'password');

$cache->set('user:42', '{"name":"Ada"}', tags: ['users', 'tenant:7'], ttl: 60);
$cache->get('user:42');              // '{"name":"Ada"}'  (null when missing)
$cache->invalidateTag('tenant:7');   // removes every key tagged tenant:7
```

`Client::connect()` gives a client that follows the [shared TagCache SDK contract](../README.md):
the same method names and behaviour as the Python, JavaScript, Go, ... clients. Values are strings,
returned exactly as stored; serialising objects is up to you (`json_encode`).

| `connect()` option | Default | Meaning |
|---|---|---|
| `url` | `http://127.0.0.1:8888` | Base URL of the server. A trailing `/` is ignored. |
| `username`, `password` | none | Sent as HTTP Basic auth. When omitted, `TAGCACHE_USERNAME` / `TAGCACHE_PASSWORD` are used if set. |
| `token` | none | Sent as `Authorization: Bearer <token>` instead of Basic auth when given. |
| `timeout` | `5.0` | Seconds allowed per request. |

### Original API

The client that existed before the shared contract is still there and unchanged: build it from a
`Config`, and `put()` / `get()` store and restore PHP values (arrays, numbers, booleans) for you,
over HTTP or the faster TCP protocol.

```php
<?php
use TagCache\Client;
use TagCache\Config;

$client = new Client(Config::fromEnv());    // or new Client(new Config([...])), see below

$client->put('user:123', ['name' => 'Alice'], ['user', 'profile'], 3600000);   // tags, then TTL in ms
$client->get('user:123');                    // ['name' => 'Alice']
$client->bulkGet(['user:123', 'user:456']);
$client->keysByTag('user');
```

Both sets of methods are on the same class, so an existing application can start using `set()`,
`add()`, `increment()` and the rest without changing how it builds its client.

### Advanced Configuration

```php
<?php
use TagCache\Client;
use TagCache\Config;

$config = new Config([
    'mode' => 'auto', // 'http', 'tcp', or 'auto'
    'http' => [
        'base_url' => 'http://localhost:8888',
        'timeout_ms' => 5000,
        'max_retries' => 3,
        'connection_pool_size' => 10,
    ],
    'tcp' => [
        'host' => 'localhost',
        'port' => 1984,
        'timeout_ms' => 2000,
        'pool_size' => 8,
        'persistent' => true,
    ],
    'auth' => [
        'username' => 'your_username',
        'password' => 'your_password',
        'auto_login' => true,
    ]
]);

$client = new Client($config);
```

## Configuration Options

### Transport Modes

| Mode | Description | Use Case |
|------|-------------|----------|
| `http` | RESTful HTTP API | Web applications, debugging |
| `tcp` | Binary TCP protocol | High-performance applications |
| `auto` | Try TCP, fallback to HTTP | Recommended for most cases |

### HTTP Configuration

```php
'http' => [
    'base_url' => 'http://localhost:8888',     // TagCache server URL
    'timeout_ms' => 5000,                      // Request timeout
    'max_retries' => 3,                        // Retry attempts
    'retry_delay_ms' => 200,                   // Delay between retries
    'connection_pool_size' => 10,              // HTTP connection pool
    'keep_alive' => true,                      // Keep connections alive
    'user_agent' => 'TagCache-PHP-SDK/1.0',   // Custom User-Agent
]
```

### TCP Configuration

```php
'tcp' => [
    'host' => 'localhost',                     // TagCache TCP host
    'port' => 1984,                           // TagCache TCP port
    'timeout_ms' => 2000,                     // Socket timeout
    'pool_size' => 8,                         // Connection pool size
    'connect_timeout_ms' => 1000,             // Connection timeout
    'persistent' => true,                     // Use persistent connections
]
```

### Environment Variables

The SDK automatically reads environment variables:

```bash
# Transport selection
TAGCACHE_MODE=auto

# HTTP settings
TAGCACHE_HTTP_URL=http://localhost:8888
TAGCACHE_HTTP_TIMEOUT=5000

# TCP settings  
TAGCACHE_TCP_HOST=localhost
TAGCACHE_TCP_PORT=1984
TAGCACHE_TCP_TIMEOUT=2000
TAGCACHE_TCP_POOL_SIZE=8

# Authentication
TAGCACHE_USERNAME=your_username
TAGCACHE_PASSWORD=your_password
TAGCACHE_TOKEN=your_bearer_token
```

## Methods

### Shared contract

These always use the HTTP API (`http.base_url`), also on a client configured for TCP, and never
serialize: values are strings in, strings out. `ttl` is in **seconds** (fractions allowed).

| Method | Returns |
|---|---|
| `set(string $key, string $value, array $tags = [], int\|float\|null $ttl = null)` | nothing; throws on failure |
| `add($key, $value, $tags = [], $ttl = null)` | `true` if stored, `false` if the key already existed |
| `get(string $key)` | the value, or `null` when missing (see the differences below) |
| `getEntry(string $key)` | a `TagCache\Models\Entry` (`key`, `value`, `tags`, `ttlMs`, `createdMs`), or `null` |
| `getMany(array $keys)` | `[key => value]` for the keys that exist |
| `delete(string $key)` | `true` if the key existed |
| `deleteMany(array $keys)` | number removed |
| `increment(string $key, int $by = 1, ?array $tags = null, $ttl = null)` | the new integer value |
| `decrement(string $key, int $by = 1, ?array $tags = null, $ttl = null)` | the new integer value |
| `invalidateTag(string $tag)` | number of keys removed |
| `invalidateTags(array $tags, string $mode = 'any')` | number removed; `'any'` = keys with at least one of the tags, `'all'` = keys with every tag |
| `keysByTag(string $tag, ?int $limit = null)` | list of key names |
| `search(tagAny: [...], tagAll: [...], prefix: '...', pattern: '...', limit: 100)` | list of arrays: `key`, `tags`, `ttl_ms`, `created_ms` (no values) |
| `flush()` | number removed. Empties the whole cache. |
| `stats()` | array: `hits`, `misses`, `puts`, `invalidations`, `items`, `bytes`, `tags`, `evictions`, `used_memory`, `max_memory`, `hit_ratio`, `eviction_policy` |
| `health()` / `isHealthy()` | `health()`: the server's reply as an array; `isHealthy()`: `true` / `false` |

For `increment` / `decrement`, `$tags` and `$ttl` replace the key's tags and lifetime when given.

### Differences from the shared contract

Where a method already existed under the contract's name, it keeps the behaviour its users rely on:

| Method | Contract | This library |
|---|---|---|
| `get()` | Returns the stored string, never parsed. | Same on a client from `Client::connect()`. On a client built with `new Client($config)` it decodes what it reads, as it always has: values written by `put()` are restored, and a numeric string becomes a number (`"42"` → `42`, `"3.50"` → `3.5`). Use `getEntry($key)->value` or `getMany()` there when you need the exact string. |
| `search()` | Returns `Entry` objects. | Returns arrays with the same fields. Also still accepts the original forms: an array of server fields (`['tag_any' => [...], 'pattern' => 'user:*']`) or a prefix/pattern string. |
| `stats()` | Returns a `Stats` object. | Returns an array with the same field names (plus `total_keys` and `total_memory_usage`). In `tcp` mode only the counters the TCP protocol reports. |
| `health()` | Returns `true`/`false`, never throws. | Returns the server's reply (`['status' => 'ok', ...]`) and throws `ConnectionException` when unreachable. `isHealthy()` has the contract's behaviour. |
| `delete()`, `keysByTag()`, `invalidateTags()`, `flush()` | Fixed HTTP requests. | Same results, sent over the configured transport (HTTP or TCP). `invalidateTags(..., 'all')` is not available over TCP. |
| `set()` without `ttl` | Server default lifetime. | Same. (`put()` without a TTL applies `cache.default_ttl_ms` when configured.) |
| Retries | Not specified. | Requests are retried per `http.max_retries` on connection errors, timeouts and 5xx replies, except `add`, `increment` and `decrement`, which are not safe to repeat. |
| Errors | See [Error Handling](#error-handling). | HTTP 404 raises `NotFoundException` and a 2xx reply that is not JSON raises `ServerException`. |

One string cannot be told apart from a value `put()` encoded: `put()` stores `null`, `true`, `false`
as `__TC_NULL__`, `__TC_TRUE__`, `__TC_FALSE__` and arrays/objects as `__TC_SERIALIZED__...`, and the
decoding `get()` turns those back. `set()` and the contract-mode `get()` do none of this.

### Original API

```php
// Store any PHP value. Returns false instead of throwing when the write fails.
$client->put(string $key, mixed $value, array $tags = [], ?int $ttlMs = null): bool

// Cache-or-compute; returns a TagCache\Models\Item (->value)
$item = $client->getOrSet('expensive:calculation', fn ($key) => compute(), ['computation'], 3600000);

// Bulk
$client->bulkGet(['key1', 'key2']): array       // [key => decoded value], missing keys left out
$client->bulkDelete(['key1', 'key2']): int
$client->invalidateKeys(['user:123', 'user:456']): int

// Tags
$client->keysByTagsAny(['user', 'admin']): array
$client->keysByTagsAll(['user', 'active']): array

// Listing (HTTP only)
$client->list(100): array

// Authentication management (HTTP only)
$client->login('username', 'password'): bool
$client->rotateCredentials(): array
```

## Restoring objects (`allowed_classes`)

`put()` stores arrays and objects with PHP's `serialize()`. Reading them back with an unrestricted
`unserialize()` would let anyone who can write to the cache make your application instantiate a
class of their choosing, so since 1.0.8 objects are **not** restored by default: they come back as
`__PHP_Incomplete_Class`. Arrays and scalars are unaffected. List the classes you do cache:

```php
$client = new Client(new Config([
    'cache' => ['allowed_classes' => [App\Models\User::class, \stdClass::class]],
]));
```

`false` (the default) allows none, a list allows those classes, `true` allows any class and should
only be used when nothing untrusted can write to the cache. In Laravel set it in
`config/tagcache.php` under `cache.allowed_classes`.

## Performance Benchmarks

Based on comprehensive testing with the TagCache server:

| Transport | Operation | Performance |
|-----------|-----------|-------------|
| HTTP | PUT | ~1,978 ops/sec |
| HTTP | GET | ~2,277 ops/sec |  
| TCP | PUT | ~17,000+ ops/sec |
| TCP | GET | ~15,000+ ops/sec |

### Performance Tips

1. **Use TCP in Production**: 8-10x faster than HTTP
2. **Enable Connection Pooling**: Reuse TCP connections
3. **Batch Operations**: Use `bulkGet`/`bulkDelete` for multiple keys
4. **Optimize TTL**: Set appropriate expiration times
5. **Tag Strategically**: Use tags for efficient invalidation

## Framework Integration

### Laravel

Create a service provider:

```php
<?php
// app/Providers/TagCacheServiceProvider.php

use TagCache\Client;
use TagCache\Config;

class TagCacheServiceProvider extends ServiceProvider 
{
    public function register() 
    {
        $this->app->singleton(Client::class, function ($app) {
            return new Client(Config::fromEnv());
        });
    }
}
```

Usage in controllers:

```php
<?php

class UserController extends Controller
{
    public function __construct(private Client $cache) {}
    
    public function show($id)
    {
        $user = $this->cache->getOrSet("user:$id", function() use ($id) {
            return User::find($id);
        }, ['user'], 3600000)->value;
        
        return response()->json($user);
    }
}
```

### Symfony

Register as a service in `services.yaml`:

```yaml
services:
    TagCache\Client:
        arguments:
            - '@TagCache\Config'
    
    TagCache\Config:
        factory: ['TagCache\Config', 'fromEnv']
```

## Error Handling

Every exception the client throws extends `TagCache\Exceptions\ApiException`. A missing key is never
an error: `get()` returns `null`, `delete()` returns `false`.

| Contract kind | Exception | When |
|---|---|---|
| `TagCacheError` (base) | `ApiException` | |
| `Unauthorized` | `UnauthorizedException` | HTTP 401. |
| `InvalidRequest` | `InvalidRequestException` | HTTP 400, a reply of `{"ok": false}` (`increment` on a non-numeric value), or an empty key. `$e->errorCode` is the server's reason: `key_too_long`, `value_too_large`, `too_many_tags`, `tag_too_long`, `out_of_memory`, ... |
| `Server` | `ServerException` | Any other non-2xx status; `$e->getCode()` is the status. |
| `Connection` | `ConnectionException`, `TimeoutException` | Could not connect / the request timed out. |

```php
use TagCache\Exceptions\{ApiException, InvalidRequestException, UnauthorizedException};

try {
    $cache->set($key, $value);
} catch (InvalidRequestException $e) {
    if ($e->errorCode === 'value_too_large') { /* ... */ }
} catch (UnauthorizedException $e) {
    // wrong credentials
} catch (ApiException $e) {
    // anything else: server error, connection failure, timeout
}
```

The original `put()` catches these itself and returns `false`.

## Testing

The tests need a running TagCache server (`tagcache server`).

```bash
composer install
./vendor/bin/phpunit                              # everything
./vendor/bin/phpunit --testsuite=conformance      # the shared contract's checklist
./vendor/bin/phpunit --testsuite=unit             # no server needed
./vendor/bin/phpstan analyse                      # level 8, configured in phpstan.neon
```

Other suites: `transport`, `feature`, `integration`, `performance`.

| Variable | Default | Used by |
|---|---|---|
| `TAGCACHE_URL` | `http://127.0.0.1:8888` | conformance suite |
| `TAGCACHE_HTTP_URL`, `TAGCACHE_TCP_HOST`, `TAGCACHE_TCP_PORT` | set in `phpunit.xml` | the other suites |
| `TAGCACHE_USERNAME`, `TAGCACHE_PASSWORD` | `admin` / `password` | all |

The conformance suite only touches keys and tags starting with `sdktest:php:`, and no test calls
`flush()`, so the suite can run against a server shared with the other SDKs' tests.

PHPStan reports errors in `src/Integrations/` unless the frameworks they extend (Laravel, Symfony,
CakePHP) are installed; the rest of `src/` is clean.

## Development

### Running Examples

```bash
# Basic usage example
php examples/basic.php

# Comprehensive feature test
php comprehensive_test.php

# Performance benchmarking
php run_tests.php
```

### Code Quality

The project maintains high code quality standards:

- **PHPStan Level 8**: Strict static analysis
- **PSR-4 Autoloading**: Clean namespace structure
- **Comprehensive Tests**: Unit, feature, integration, and performance tests
- **Type Safety**: Full PHP 8.1+ type declarations

## Troubleshooting

### Connection Issues

1. **Check server status**: Ensure TagCache is running on expected ports
2. **Verify credentials**: Check the environment variables (server default: `admin` / `password`)
3. **Network connectivity**: Test with `telnet localhost 1984` (TCP) or `curl http://localhost:8888/health` (HTTP)

### Performance Issues

1. **Use TCP transport**: Set `mode => 'tcp'` for best performance  
2. **Tune timeouts**: Adjust `timeout_ms` based on network conditions
3. **Connection pooling**: Increase `pool_size` for high-concurrency applications
4. **Batch operations**: Use `bulkGet`/`bulkDelete` instead of individual calls

### Debug Mode

Enable debug logging:

```php
$config = new Config([
    'http' => ['debug' => true],
    'tcp' => ['debug' => true],
]);
```

## License

MIT License. See [LICENSE](LICENSE) file for details.

## Contributing

1. Fork the repository
2. Create a feature branch (`git checkout -b feature/amazing-feature`)
3. Run tests (`./vendor/bin/phpunit`) 
4. Commit changes (`git commit -am 'Add amazing feature'`)
5. Push to branch (`git push origin feature/amazing-feature`)
6. Open a Pull Request

## Support

- 📖 **Documentation**: This README and inline code comments
- 🐛 **Bug Reports**: [GitHub Issues](https://github.com/aminshamim/tagcache/issues)
- 💡 **Feature Requests**: [GitHub Discussions](https://github.com/aminshamim/tagcache/discussions)
- 📧 **Email**: [your-email@domain.com](mailto:your-email@domain.com)
