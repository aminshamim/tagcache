<?php declare(strict_types=1);

namespace TagCache\Tests;

use PHPUnit\Framework\TestCase;
use TagCache\Client;
use TagCache\Exceptions\ApiException;
use TagCache\Exceptions\ConnectionException;
use TagCache\Exceptions\InvalidRequestException;
use TagCache\Exceptions\UnauthorizedException;

/**
 * The conformance checklist of the shared SDK contract (sdk/README.md), over HTTP against a running server.
 * Test numbers are the checklist's. Only keys and tags starting with P are touched, and flush() is never
 * called, so this is safe next to the other SDKs' suites on a shared server.
 */
class ConformanceTest extends TestCase
{
    private const P = 'sdktest:php:';
    private const UNREACHABLE = 'http://127.0.0.1:1';

    private Client $cache;

    private static function env(string $name, string $default): string
    {
        $value = getenv($name);
        return $value === false || $value === '' ? $default : $value;
    }

    private static function url(): string
    {
        return self::env('TAGCACHE_URL', 'http://127.0.0.1:8888');
    }

    private static function client(?string $password = null): Client
    {
        return Client::connect(self::url(), self::env('TAGCACHE_USERNAME', 'admin'), $password ?? self::env('TAGCACHE_PASSWORD', 'password'));
    }

    protected function setUp(): void
    {
        $this->cache = self::client();
        $this->removeTestKeys();
    }

    protected function tearDown(): void
    {
        $this->removeTestKeys();
    }

    private function removeTestKeys(): void
    {
        $this->cache->deleteMany(array_column($this->cache->search(prefix: self::P, limit: 10000), 'key'));
    }

    /**
     * @param mixed ...$query named search() options
     * @return string[] the matching keys, sorted
     */
    private function found(mixed ...$query): array
    {
        $keys = array_column($this->cache->search(...$query), 'key');
        sort($keys);
        return $keys;
    }

    /**
     * @param array<string, string> $entries
     * @return string[]
     */
    private static function sortedKeys(array $entries): array
    {
        $keys = array_keys($entries);
        sort($keys);
        return $keys;
    }

    public function test01ValuesAreReturnedUnchanged(): void
    {
        foreach (['hello', '42', '3.50', '{"a":1}', 'true', 'null', '', "línea\n2", '__TC_NULL__'] as $value) {
            $this->cache->set(self::P . 'v', $value);
            $this->assertSame($value, $this->cache->get(self::P . 'v'));
        }
    }

    public function test02MissingKey(): void
    {
        $this->assertNull($this->cache->get(self::P . 'missing'));
        $this->assertFalse($this->cache->delete(self::P . 'missing'));
    }

    public function test03AwkwardKey(): void
    {
        $key = self::P . 'a/b c?d#e=ü%41';
        $this->cache->set($key, 'x', [self::P . 'awkward']);
        $this->assertSame('x', $this->cache->get($key));
        $this->assertSame($key, $this->cache->getEntry($key)?->key);
        $this->assertTrue($this->cache->delete($key));
        $this->assertNull($this->cache->get($key));
    }

    public function test04Add(): void
    {
        $this->assertTrue($this->cache->add(self::P . 'once', 'first'));
        $this->assertFalse($this->cache->add(self::P . 'once', 'second'));
        $this->assertSame('first', $this->cache->get(self::P . 'once'));
    }

    public function test05Counters(): void
    {
        $this->assertSame(1, $this->cache->increment(self::P . 'n'));
        $this->assertSame(11, $this->cache->increment(self::P . 'n', 10));
        $this->assertSame(7, $this->cache->decrement(self::P . 'n', 4));

        $this->cache->set(self::P . 'word', 'abc');
        $this->expectException(InvalidRequestException::class);
        $this->cache->increment(self::P . 'word');
    }

    public function test06Ttl(): void
    {
        $this->cache->set(self::P . 'ttl', 'x', ttl: 60);
        $remaining = $this->cache->getEntry(self::P . 'ttl')?->ttlMs;
        $this->assertGreaterThan(0, $remaining);
        $this->assertLessThanOrEqual(60000, $remaining);

        $this->cache->set(self::P . 'forever', 'x');
        $this->assertNull($this->cache->getEntry(self::P . 'forever')?->ttlMs);

        $this->cache->set(self::P . 'brief', 'x', ttl: 0.05);
        usleep(200000);
        $this->assertNull($this->cache->get(self::P . 'brief'));
    }

    public function test07GetEntry(): void
    {
        $this->cache->set(self::P . 'e', '42', [self::P . 't1', self::P . 't2']);
        $entry = $this->cache->getEntry(self::P . 'e');

        $this->assertNotNull($entry);
        $this->assertSame(self::P . 'e', $entry->key);
        $this->assertSame('42', $entry->value);
        $this->assertEqualsCanonicalizing([self::P . 't1', self::P . 't2'], $entry->tags);
        $this->assertGreaterThan(0, $entry->createdMs);
        $this->assertNull($this->cache->getEntry(self::P . 'missing'));
    }

    public function test08GetMany(): void
    {
        $this->cache->set(self::P . 'm1', '1');
        $this->cache->set(self::P . 'm2', '{"b":2}');

        $this->assertSame(
            [self::P . 'm1' => '1', self::P . 'm2' => '{"b":2}'],
            $this->cache->getMany([self::P . 'm1', self::P . 'm2', self::P . 'missing'])
        );
    }

    public function test09DeleteMany(): void
    {
        $this->cache->set(self::P . 'd1', 'x');
        $this->cache->set(self::P . 'd2', 'x');

        $this->assertSame(2, $this->cache->deleteMany([self::P . 'd1', self::P . 'd2', self::P . 'missing']));
    }

    public function test10InvalidateTag(): void
    {
        $this->cache->set(self::P . 'a', 'x', [self::P . 'red']);
        $this->cache->set(self::P . 'b', 'x', [self::P . 'red', self::P . 'blue']);
        $this->cache->set(self::P . 'c', 'x', [self::P . 'blue']);

        $this->assertSame(2, $this->cache->invalidateTag(self::P . 'red'));
        $this->assertSame([self::P . 'c' => 'x'], $this->cache->getMany([self::P . 'a', self::P . 'b', self::P . 'c']));
    }

    public function test11InvalidateTags(): void
    {
        $all = [self::P . 'a', self::P . 'b', self::P . 'c'];
        $fill = function (): void {
            $this->cache->set(self::P . 'a', 'x', [self::P . 'red']);
            $this->cache->set(self::P . 'b', 'x', [self::P . 'red', self::P . 'blue']);
            $this->cache->set(self::P . 'c', 'x', [self::P . 'green']);
        };

        $fill();
        $this->assertSame(1, $this->cache->invalidateTags([self::P . 'red', self::P . 'blue'], 'all'));
        $this->assertSame([self::P . 'a', self::P . 'c'], self::sortedKeys($this->cache->getMany($all)));

        $fill();
        $this->assertSame(2, $this->cache->invalidateTags([self::P . 'red', self::P . 'blue']));
        $this->assertSame([self::P . 'c'], self::sortedKeys($this->cache->getMany($all)));
    }

    public function test12KeysByTag(): void
    {
        foreach (['a', 'b', 'c'] as $name) {
            $this->cache->set(self::P . $name, 'x', [self::P . 'group']);
        }

        $this->assertEqualsCanonicalizing([self::P . 'a', self::P . 'b', self::P . 'c'], $this->cache->keysByTag(self::P . 'group'));
        $this->assertCount(2, $this->cache->keysByTag(self::P . 'group', 2));
    }

    public function test13Search(): void
    {
        $this->cache->set(self::P . 's:1', 'x', [self::P . 'red']);
        $this->cache->set(self::P . 's:2', 'x', [self::P . 'red', self::P . 'blue']);
        $this->cache->set(self::P . 'other', 'x', [self::P . 'blue']);

        $this->assertSame([self::P . 'other', self::P . 's:1', self::P . 's:2'], $this->found(tagAny: [self::P . 'red', self::P . 'blue']));
        $this->assertSame([self::P . 's:2'], $this->found(tagAll: [self::P . 'red', self::P . 'blue']));
        $this->assertSame([self::P . 's:1', self::P . 's:2'], $this->found(prefix: self::P . 's:'));
        $this->assertSame([self::P . 's:1', self::P . 's:2'], $this->found(pattern: self::P . 's:?'));
        // the original array form, where "prefix" is accepted as well as the server's "q"
        $this->assertSame([self::P . 's:1', self::P . 's:2'], $this->found(['prefix' => self::P . 's:']));

        $found = $this->cache->search(tagAll: [self::P . 'red', self::P . 'blue'])[0];
        $this->assertArrayNotHasKey('value', $found);
        $this->assertEqualsCanonicalizing([self::P . 'blue', self::P . 'red'], $found['tags']);
    }

    public function test14Stats(): void
    {
        $this->cache->set(self::P . 'counted', 'x');
        $stats = $this->cache->stats();

        $this->assertGreaterThanOrEqual(1, $stats['items']);
        $this->assertGreaterThanOrEqual(1, $stats['puts']);
        foreach (['hits', 'misses', 'invalidations', 'bytes', 'tags', 'evictions', 'used_memory', 'max_memory'] as $field) {
            $this->assertIsInt($stats[$field], $field);
        }
        $this->assertGreaterThanOrEqual(0.0, $stats['hit_ratio']);
        $this->assertLessThanOrEqual(1.0, $stats['hit_ratio']);
        $this->assertIsString($stats['eviction_policy']);
    }

    public function test15Health(): void
    {
        $this->assertTrue($this->cache->isHealthy());
        $this->assertSame('ok', $this->cache->health()['status']);
        $this->assertFalse(Client::connect(self::UNREACHABLE, timeout: 1)->isHealthy());
    }

    public function test16WrongPasswordIsUnauthorized(): void
    {
        $this->expectException(UnauthorizedException::class);
        self::client('wrong-' . self::env('TAGCACHE_PASSWORD', 'password'))->get(self::P . 'x');
    }

    public function test16UnreachableServerIsAConnectionError(): void
    {
        $this->assertTrue(is_subclass_of(ConnectionException::class, ApiException::class));
        $this->expectException(ConnectionException::class);
        Client::connect(self::UNREACHABLE, timeout: 1)->get(self::P . 'x');
    }

    public function test16EmptyKeyIsRejectedLocally(): void
    {
        try {
            $this->cache->get('');
            $this->fail('expected InvalidRequestException');
        } catch (InvalidRequestException $e) {
            $this->assertSame('empty_key', $e->errorCode);
        }
    }

    public function test17KeyTooLong(): void
    {
        try {
            $this->cache->set(self::P . str_repeat('k', 1025), 'x');
            $this->fail('expected InvalidRequestException');
        } catch (InvalidRequestException $e) {
            $this->assertSame('key_too_long', $e->errorCode);
        }
    }

    public function test18Token(): void
    {
        $context = stream_context_create(['http' => [
            'method' => 'POST',
            'header' => 'Content-Type: application/json',
            'content' => json_encode(['username' => self::env('TAGCACHE_USERNAME', 'admin'), 'password' => self::env('TAGCACHE_PASSWORD', 'password')]),
            'timeout' => 5,
        ]]);
        $token = json_decode((string)file_get_contents(self::url() . '/auth/login', false, $context), true)['token'];

        $cache = Client::connect(self::url(), token: $token);
        $cache->set(self::P . 'tok', 'x');
        $this->assertSame('x', $cache->get(self::P . 'tok'));

        // the token is what authenticates: a wrong one is refused
        $this->expectException(UnauthorizedException::class);
        Client::connect(self::url(), token: 'not-' . $token)->get(self::P . 'tok');
    }

    /**
     * Not in the checklist: a client made the original way keeps decoding what get() reads.
     */
    public function testOriginalClientStillDecodesValues(): void
    {
        $legacy = new Client(new \TagCache\Config([
            'mode' => 'http',
            'http' => ['base_url' => self::url()],
            'auth' => ['username' => self::env('TAGCACHE_USERNAME', 'admin'), 'password' => self::env('TAGCACHE_PASSWORD', 'password')],
        ]));

        $legacy->put(self::P . 'legacy', ['a' => 1]);
        $this->assertSame(['a' => 1], $legacy->get(self::P . 'legacy'));

        $legacy->put(self::P . 'legacy', '42');
        $this->assertSame(42, $legacy->get(self::P . 'legacy'));
        $this->assertSame('42', $legacy->getEntry(self::P . 'legacy')?->value);

        // a string that looks like JSON used to be JSON-decoded by the server on the way out
        $legacy->put(self::P . 'legacy', '{"a":1}');
        $this->assertSame('{"a":1}', $legacy->get(self::P . 'legacy'));
        $this->assertSame([self::P . 'legacy' => '{"a":1}'], $legacy->bulkGet([self::P . 'legacy']));
    }
}
