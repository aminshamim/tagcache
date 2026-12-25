<?php declare(strict_types=1);

namespace TagCache\Tests\Feature;

use PHPUnit\Framework\TestCase;
use TagCache\Client;
use TagCache\Config;
use TagCache\Transport\HttpTransport;
use TagCache\Exceptions\NotFoundException;
use TagCache\Exceptions\ApiException;

/**
 * @covers \TagCache\Client
 */
class ClientTest extends TestCase
{
    private Client $client;
    private Config $config;
    
    protected function setUp(): void
    {
        $this->config = new Config([
            'mode' => 'http',
            'http' => [
                'base_url' => $_ENV['TAGCACHE_HTTP_URL'] ?? 'http://localhost:8888',
                'timeout_ms' => 5000,
                'debug' => true,
            ],
            'auth' => [
                'username' => $_ENV['TAGCACHE_USERNAME'] ?? 'admin',
                'password' => $_ENV['TAGCACHE_PASSWORD'] ?? 'password',
            ],
        ]);
        $this->client = new Client($this->config);
    }
    
    public function testPutAndGet(): void
    {
        $key = 'test:key:' . uniqid();
        $value = 'test-value-' . time();
        $tags = ['test', 'unit'];
        
        // Put - use longer TTL to avoid expiration
        $putResult = $this->client->put($key, $value, $tags, 30000); // 30 seconds
        $this->assertTrue($putResult, 'PUT operation returned false, check server logs');
        
        // Get
        $result = $this->client->get($key);
        $this->assertSame($value, $result);
        
        // Cleanup
        $this->assertTrue($this->client->delete($key));
    }
    
    public function testGetNonExistent(): void
    {
        $result = $this->client->get('non-existent-key-' . uniqid());
        $this->assertNull($result);
    }
    
    public function testDeleteNonExistent(): void
    {
        $this->assertFalse($this->client->delete('non-existent-key-' . uniqid()));
    }
    
    public function testPutWithTags(): void
    {
        $key1 = 'test:tag1:' . uniqid();
        $key2 = 'test:tag2:' . uniqid();
        $value = 'tagged-value';
        $tag = 'tag-' . uniqid();
        
        // Put with tags
        $this->assertTrue($this->client->put($key1, $value, [$tag], 300));
        $this->assertTrue($this->client->put($key2, $value, [$tag], 300));
        
        // Get keys by tag
        $keys = $this->client->getKeysByTag($tag);
        $this->assertContains($key1, $keys);
        $this->assertContains($key2, $keys);
        $this->assertCount(2, $keys);
        
        // Invalidate by tag
        $this->assertTrue($this->client->invalidateByTag($tag));
        
        // Verify deletion
        $this->assertNull($this->client->get($key1));
    }
    
    public function testBulkOperations(): void
    {
        $keys = [
            'bulk:1:' . uniqid() => 'value1',
            'bulk:2:' . uniqid() => 'value2',
            'bulk:3:' . uniqid() => 'value3',
        ];
        
        // Put all keys
        foreach ($keys as $key => $value) {
            $this->assertTrue($this->client->put($key, $value, ['bulk'], 300));
        }
        
        // Bulk get
        $results = $this->client->bulkGet(array_keys($keys));
        $this->assertCount(3, $results);
        foreach ($keys as $key => $value) {
            $this->assertArrayHasKey($key, $results);
            $this->assertSame($value, $results[$key]);
        }
        
        // Bulk delete
        $this->assertGreaterThan(0, $this->client->bulkDelete(array_keys($keys)));
        
        // Verify deletion
        $results = $this->client->bulkGet(array_keys($keys));
        foreach ($results as $result) {
            $this->assertNull($result);
        }
    }
    
    public function testStats(): void
    {
        $stats = $this->client->getStats();
        $this->assertIsArray($stats);
        $this->assertArrayHasKey('items', $stats);
        $this->assertArrayHasKey('bytes', $stats);
    }
    
    public function testHealth(): void
    {
        $health = $this->client->health();
        $this->assertIsArray($health);
        $this->assertArrayHasKey('status', $health);
        $this->assertSame('ok', $health['status']);
    }
    
    public function testSearch(): void
    {
        $prefix = 'search:test:' . uniqid() . ':';
        $keys = [
            $prefix . 'apple' => 'fruit',
            $prefix . 'application' => 'software',
            $prefix . 'banana' => 'fruit',
        ];
        
        // Put test data
        foreach ($keys as $key => $value) {
            $this->assertTrue($this->client->put($key, $value, ['search'], 300));
        }
        
        // Search by prefix
        $results = $this->client->search(['prefix' => $prefix]);
        $this->assertGreaterThanOrEqual(3, count($results));
        
        // Search with pattern  
        $results = $this->client->search(['pattern' => $prefix . 'app*']);
        $foundKeys = array_column($results, 'key');
        $this->assertContains($prefix . 'apple', $foundKeys);
        $this->assertContains($prefix . 'application', $foundKeys);
        
        // Cleanup
        foreach (array_keys($keys) as $key) {
            $this->client->delete($key);
        }
    }
    
    public function testTagHelpers(): void
    {
        $key = 'helper:test:' . uniqid();
        $tag = 'helper-tag-' . uniqid();
        
        // Put with tag
        $this->assertTrue($this->client->putWithTag($key, 'value', $tag, 300));
        
        // Verify key exists
        $this->assertSame('value', $this->client->get($key));
        
        // Get keys by tag
        $keys = $this->client->getKeysByTag($tag);
        $this->assertContains($key, $keys);
        
        // Delete by tag
        $this->assertGreaterThan(0, $this->client->deleteByTag($tag));
        
        // Verify deletion
        $this->assertNull($this->client->get($key));
    }
    
    public function testInvalidateByKey(): void
    {
        $key = 'invalidate:test:' . uniqid();
        $value = 'test-value';
        
        // Put key
        $this->assertTrue($this->client->put($key, $value, ['invalidate'], 300));
        $this->assertSame($value, $this->client->get($key));
        
        // Invalidate by key
        $this->assertTrue($this->client->invalidateByKey($key));
        
        // Verify deletion
        $this->assertNull($this->client->get($key));
    }

    public function testGetOrSetComputesOnceThenReturnsTheCachedValue(): void
    {
        $key = 'feature:test:getorset:' . uniqid();
        $calls = 0;
        $producer = function () use (&$calls) {
            $calls++;
            return 'computed';
        };

        $this->assertSame('computed', $this->client->getOrSet($key, $producer, [], 60000)->value);
        $this->assertSame('computed', $this->client->getOrSet($key, $producer, [], 60000)->value);
        $this->assertSame(1, $calls);

        $this->client->delete($key);
    }
}
