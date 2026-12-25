<?php declare(strict_types=1);

/**
 * TagCache PHP SDK - High-performance client for TagCache server
 *
 * @author Md. Aminul Islam Sarker <aminshamim@gmail.com>
 * @link https://github.com/aminshamim/tagcache
 * @link https://www.linkedin.com/in/aminshamim/
 */

namespace TagCache;

use TagCache\Contracts\ClientInterface;
use TagCache\Exceptions\ApiException;
use TagCache\Exceptions\InvalidRequestException;
use TagCache\Exceptions\NotFoundException;
use TagCache\Models\Entry;
use TagCache\Models\Item;
use TagCache\Transport\HttpTransport;
use TagCache\Transport\TcpTransport;
use TagCache\Transport\TransportInterface;

final class Client implements ClientInterface
{
    private Config $config;
    private TransportInterface $transport;
    /** HTTP API access for the shared-contract methods, whatever the configured transport */
    private ?HttpTransport $http = null;
    /** Set by connect(): get() returns stored strings unparsed */
    private bool $rawStrings = false;

    public function __construct(?Config $config = null, ?TransportInterface $transport = null)
    {
        $this->config = $config ?? (function_exists('config') ? new Config(config('tagcache') ?? []) : Config::fromEnv());
        if ($transport) { $this->transport = $transport; }
        else {
            $mode = strtolower($this->config->mode);
            if ($mode === 'tcp') $this->transport = new TcpTransport($this->config);
            elseif ($mode === 'auto') {
                try { $this->transport = new TcpTransport($this->config); }
                catch (\Throwable $e) { $this->transport = new HttpTransport($this->config); }
            } else { $this->transport = new HttpTransport($this->config); }
        }
    }

    /**
     * A client that follows the shared TagCache SDK contract (sdk/README.md): it talks HTTP, and get()
     * returns the stored string exactly as stored ("42" stays "42") instead of decoding it.
     *
     * @param float $timeout seconds allowed per request
     */
    public static function connect(
        string $url = 'http://127.0.0.1:8888',
        ?string $username = null,
        ?string $password = null,
        ?string $token = null,
        float $timeout = 5.0,
    ): self {
        $client = new self(new Config([
            'mode' => 'http',
            'http' => ['base_url' => $url, 'timeout_ms' => (int)ceil($timeout * 1000)],
            'auth' => ['username' => $username, 'password' => $password, 'token' => $token],
        ]));
        $client->rawStrings = true;
        return $client;
    }

    // ---- Shared SDK contract (sdk/README.md). These always use the HTTP API and never serialize. ----

    /**
     * Store a string under $key, replacing what was there. Throws on failure (put() returns false instead).
     *
     * @param string[] $tags
     * @param int|float|null $ttl lifetime in seconds; null = the server default (normally: never expires)
     */
    public function set(string $key, string $value, array $tags = [], int|float|null $ttl = null): void
    {
        $this->api('POST', '/put', self::body($key, ['value' => $value], $tags, $ttl));
    }

    /**
     * Store a string only if $key does not exist. True if it was stored.
     *
     * @param string[] $tags
     * @param int|float|null $ttl lifetime in seconds
     */
    public function add(string $key, string $value, array $tags = [], int|float|null $ttl = null): bool
    {
        return (bool)($this->api('POST', '/add', self::body($key, ['value' => $value], $tags, $ttl), false)['added'] ?? false);
    }

    /**
     * Add $by to a counter (created at $by if missing) and return the new value.
     * $tags and $ttl, when given, replace the key's tags and lifetime.
     *
     * @param string[]|null $tags
     * @param int|float|null $ttl lifetime in seconds
     */
    public function increment(string $key, int $by = 1, ?array $tags = null, int|float|null $ttl = null): int
    {
        return (int)$this->api('POST', '/incr', self::body($key, ['by' => $by], $tags, $ttl), false)['value'];
    }

    /**
     * Subtract $by from a counter and return the new value.
     *
     * @param string[]|null $tags
     * @param int|float|null $ttl lifetime in seconds
     */
    public function decrement(string $key, int $by = 1, ?array $tags = null, int|float|null $ttl = null): int
    {
        return (int)$this->api('POST', '/decr', self::body($key, ['by' => $by], $tags, $ttl), false)['value'];
    }

    /**
     * The stored string with its tags, remaining lifetime and creation time, or null when missing.
     */
    public function getEntry(string $key): ?Entry
    {
        $data = $this->api('GET', '/keys/' . self::segment($key) . '?raw=true');
        if (($data['error'] ?? null) === 'not_found') {
            return null;
        }
        return new Entry($data['key'], $data['value'] ?? null, $data['tags'] ?? [], $data['ttl_ms'] ?? null, $data['created_ms'] ?? null);
    }

    /**
     * Stored strings for the keys that exist; missing keys are left out.
     *
     * @param string[] $keys
     * @return array<string, string>
     */
    public function getMany(array $keys): array
    {
        $items = $this->api('POST', '/keys/bulk/get', ['keys' => array_values($keys), 'raw' => true])['items'] ?? [];
        return array_column($items, 'value', 'key');
    }

    /**
     * Remove several keys. Returns how many existed.
     *
     * @param string[] $keys
     */
    public function deleteMany(array $keys): int
    {
        return (int)($this->api('POST', '/invalidate/keys', ['keys' => array_values($keys)])['count'] ?? 0);
    }

    /**
     * Remove every key carrying $tag. Returns how many were removed.
     */
    public function invalidateTag(string $tag): int
    {
        return (int)($this->api('POST', '/invalidate-tag', ['tag' => $tag])['count'] ?? 0);
    }

    /**
     * True if the server is up; false, instead of an exception, when it cannot be reached.
     */
    public function isHealthy(): bool
    {
        try {
            return ($this->health()['status'] ?? null) === 'ok';
        } catch (ApiException) {
            return false;
        }
    }

    /**
     * @param array<string, mixed>|null $json
     * @return array<string, mixed>
     */
    private function api(string $method, string $path, ?array $json = null, bool $retry = true): array
    {
        $this->http ??= $this->transport instanceof HttpTransport ? $this->transport : new HttpTransport($this->config);
        return $this->http->call($method, $path, $json, $retry);
    }

    /** $key percent-encoded as one URL path segment. An empty segment would hit a different route. */
    private static function segment(string $key): string
    {
        if ($key === '') {
            throw new InvalidRequestException('empty_key');
        }
        return rawurlencode($key);
    }

    /**
     * @param array<string, mixed> $fields
     * @param string[]|null $tags
     * @return array<string, mixed>
     */
    private static function body(string $key, array $fields, ?array $tags, int|float|null $ttl): array
    {
        self::segment($key); // rejects an empty key
        $body = ['key' => $key] + $fields;
        if ($tags !== null) {
            $body['tags'] = array_values($tags);
        }
        if ($ttl !== null) {
            $body['ttl_ms'] = max(1, (int)ceil($ttl * 1000)); // integer milliseconds, at least 1
        }
        return $body;
    }

    // ---- Original API ----

    /**
     * @param string[] $tags
     */
    public function put(string $key, mixed $value, array $tags = [], ?int $ttlMs = null): bool
    {
        // Use default TTL from config if not specified
        if ($ttlMs === null) {
            $ttlMs = $this->config->cache['default_ttl_ms'] ?? null;
        }

        try {
            return $this->transport->put($key, $value, $ttlMs, $tags);
        } catch (\Throwable $e) {
            // Log error in debug mode
            if (($this->config->http['debug'] ?? false) || ($this->config->tcp['debug'] ?? false)) {
                error_log("TagCache put error: " . $e->getMessage());
            }
            return false;
        }
    }

    /**
     * The value stored under $key, or null when missing.
     *
     * From connect(): the stored string, unparsed. Otherwise the decoded value: what put() serialized is
     * restored, and a numeric string comes back as int or float ("42" becomes 42).
     */
    public function get(string $key): mixed
    {
        if ($this->rawStrings) {
            return $this->api('GET', '/get/' . self::segment($key))['value'] ?? null;
        }
        try {
            $res = $this->transport->get($key);
            // Tests generally expect raw value when get() used directly for backward compatibility
            if (array_key_exists('value', $res)) return $res['value'];
            if (array_key_exists('value_raw', $res)) return $res['value_raw'];
            return $res; // fallback: return array/metadata
        } catch (NotFoundException $e) {
            return null;
        }
    }

    public function delete(string $key): bool
    {
        return $this->transport->delete($key);
    }

    /**
     * @param string[] $keys
     */
    public function invalidateKeys(array $keys): int
    {
        return $this->transport->invalidateKeys($keys);
    }

    /**
     * @param string[] $tags
     */
    public function invalidateTags(array $tags, string $mode = 'any'): int
    {
        return $this->transport->invalidateTags($tags, $mode);
    }

    /**
     * @param string[] $keys
     * @return array<string, mixed>
     */
    public function bulkGet(array $keys): array
    {
        $raw = $this->transport->bulkGet($keys);
        $out = [];
        foreach ($raw as $k => $res) {
            // Return raw values for backward compatibility, like get() method
            if ($res) {
                if (array_key_exists('value', $res)) $out[$k] = $res['value'];
                elseif (array_key_exists('value_raw', $res)) $out[$k] = $res['value_raw'];
                else $out[$k] = $res;
            }
            // Skip missing keys (don't add them to result)
        }
        return $out;
    }

    /**
     * @param string[] $keys
     */
    public function bulkDelete(array $keys): int
    {
        return $this->transport->bulkDelete($keys);
    }

    /**
     * Find keys by tags, key prefix or glob pattern: search(tagAny: ['a', 'b'], prefix: 'user:', limit: 50).
     * The original forms still work: an array of server fields (tag_any, tag_all, q or prefix, pattern,
     * limit), or a string that is a prefix, or a pattern when it contains * or ?.
     *
     * @param array<string, mixed>|string $params
     * @param string[]|null $tagAny keys carrying at least one of these tags
     * @param string[]|null $tagAll keys carrying every one of these tags
     * @return array<int, array<string, mixed>> one array per key: key, tags, ttl_ms, created_ms (no value)
     */
    public function search(
        array|string $params = [],
        ?array $tagAny = null,
        ?array $tagAll = null,
        ?string $prefix = null,
        ?string $pattern = null,
        ?int $limit = null,
    ): array {
        // A string is a key prefix, or a glob pattern when it contains * or ?
        if (is_string($params)) {
            $params = [strpbrk($params, '*?') === false ? 'q' : 'pattern' => $params, 'limit' => 1000];
        }
        if (isset($params['prefix'])) { // the server calls the prefix "q" and ignores "prefix"
            $params['q'] ??= $params['prefix'];
            unset($params['prefix']);
        }
        $named = ['tag_any' => $tagAny, 'tag_all' => $tagAll, 'q' => $prefix, 'pattern' => $pattern, 'limit' => $limit];
        $params = array_filter($named, fn ($value) => $value !== null) + $params;
        if ($params === []) {
            $params = ['limit' => null]; // an empty PHP array would be sent as a JSON list, which the server rejects
        }

        // The TCP protocol has no search command, so a TCP client searches over HTTP
        $response = $this->transport instanceof TcpTransport
            ? $this->api('POST', '/search', $params)
            : $this->transport->search($params);
        return $response['keys'] ?? [];
    }

    /**
     * @return array<string, mixed>
     */
    public function stats(): array
    {
        return $this->transport->stats();
    }

    /**
     * @return array<string, mixed>
     */
    public function getStats(): array
    {
        return $this->stats();
    }

    /**
     * @return array<string, mixed>
     */
    public function list(int $limit = 100): array
    {
        return $this->transport->list($limit);
    }

    public function getOrSet(string $key, callable $producer, array $tags = [], ?int $ttlMs = null): Item
    {
        $found = $this->get($key);
        if ($found !== null) return new Item($key, $found, null, $tags);

        // Use default TTL from config if not specified
        if ($ttlMs === null) {
            $ttlMs = $this->config->cache['default_ttl_ms'] ?? null;
        }

        $value = $producer($key);
        $this->put($key, $value, $tags, $ttlMs);
        return new Item($key, $value, $ttlMs, $tags);
    }

    /**
     * @return array<string>
     */
    public function keysByTag(string $tag, ?int $limit = null): array
    {
        // Use direct transport method which all transports support
        $keys = $this->transport->getKeysByTag($tag);

        // Apply limit if specified
        if ($limit !== null && count($keys) > $limit) {
            return array_slice($keys, 0, $limit);
        }

        return $keys;
    }

    /**
     * @return array<string>
     */
    public function keysByTagsAny(array $tags, ?int $limit = null): array
    {
        $res = $this->search(['tag_any' => array_values($tags), 'limit' => $limit]);
        $keys = [];
        foreach ($res as $it) {
            $keys[] = $it['key'];
        }
        return $keys;
    }

    /**
     * @return array<string>
     */
    public function keysByTagsAll(array $tags, ?int $limit = null): array
    {
        $res = $this->search(['tag_all' => array_values($tags), 'limit' => $limit]);
        $keys = [];
        foreach ($res as $it) {
            $keys[] = $it['key'];
        }
        return $keys;
    }

    public function flush(): int
    {
        return $this->transport->flush();
    }

    public function health(): array
    {
        return $this->transport->health();
    }

    public function login(string $username, string $password): bool
    {
        return $this->transport->login($username, $password);
    }

    public function rotateCredentials(): array
    {
        return $this->transport->rotateCredentials();
    }

    public function setupRequired(): bool
    {
        return $this->transport->setupRequired();
    }

    // Helper methods for convenience and test compatibility
    public function putWithTag(string $key, mixed $value, string $tag, ?int $ttlMs = null): bool
    {
        return $this->put($key, $value, [$tag], $ttlMs);
    }

    public function deleteByTag(string $tag): int
    {
        return $this->invalidateTags([$tag]);
    }

    /**
     * @return array<string>
     */
    public function getKeysByTag(string $tag): array
    {
        return $this->keysByTag($tag);
    }

    public function invalidateByTag(string $tag): bool
    {
        return $this->invalidateTags([$tag]) > 0;
    }

    public function invalidateByKey(string $key): bool
    {
        return $this->delete($key);
    }

    /**
     * Get transport instance for advanced usage
     */
    public function getTransport(): TransportInterface
    {
        return $this->transport;
    }

    /**
     * Get configuration instance
     */
    public function getConfig(): Config
    {
        return $this->config;
    }
}
