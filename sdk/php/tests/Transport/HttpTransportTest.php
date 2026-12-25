<?php declare(strict_types=1);

namespace TagCache\Tests\Transport;

use PHPUnit\Framework\TestCase;
use TagCache\Config;
use TagCache\Transport\HttpTransport;
use TagCache\Exceptions\ConnectionException;
use TagCache\Exceptions\TimeoutException;
use TagCache\Exceptions\NotFoundException;
use TagCache\Exceptions\UnauthorizedException;
use TagCache\Exceptions\ServerException;

/**
 * @covers \TagCache\Transport\HttpTransport
 */
class HttpTransportTest extends TestCase
{
    private Config $config;
    private HttpTransport $transport;
    
    protected function setUp(): void
    {
        $config = new \TagCache\Config([
            'mode' => 'http',
            'http' => [
                'base_url' => $_ENV['TAGCACHE_HTTP_URL'] ?? 'http://localhost:8888',
                'timeout_ms' => 5000,
                'max_retries' => 2,
                'retry_delay_ms' => 100,
            ],
        ]);
        $this->transport = new HttpTransport($config);
    }
    
    public function testPutAndGet(): void
    {
        $key = 'http:test:' . uniqid();
        $value = 'test-value';
        $tags = ['http', 'test'];
        
        // Put
        $this->transport->put($key, $value, 300, $tags);
        // Put returns void, so just check no exception was thrown
        
        // Get
        $result = $this->transport->get($key);
        $this->assertSame($value, $result['value']);
        
        // Delete
        $result = $this->transport->delete($key);
        $this->assertTrue($result);
    }
    
    public function testGetNonExistent(): void
    {
        $this->expectException(NotFoundException::class);
        $this->transport->get('non-existent-' . uniqid());
    }
    
    public function testBulkOperations(): void
    {
        $keys = [
            'bulk:http:1:' . uniqid(),
            'bulk:http:2:' . uniqid(),
            'bulk:http:3:' . uniqid(),
        ];
        
        // Put test data
        foreach ($keys as $i => $key) {
            $this->assertTrue($this->transport->put($key, "value$i", 300, ['bulk']));
        }
        
        // Bulk get
        $results = $this->transport->bulkGet($keys);
        $this->assertCount(3, $results);
        $this->assertSame('value0', $results[$keys[0]]['value']);
        $this->assertSame('value1', $results[$keys[1]]['value']);
        $this->assertSame('value2', $results[$keys[2]]['value']);
        
        // Bulk delete
        $this->assertGreaterThan(0, $this->transport->bulkDelete($keys));
        
        // Verify deletion
        $results = $this->transport->bulkGet($keys);
        foreach ($results as $result) {
            $this->assertNull($result);
        }
    }
    
    public function testGetKeysByTag(): void
    {
        $tag = 'http-tag-' . uniqid();
        $keys = [
            'tagged:1:' . uniqid(),
            'tagged:2:' . uniqid(),
        ];
        
        // Put tagged keys
        foreach ($keys as $key) {
            $this->assertTrue($this->transport->put($key, 'value', 300, [$tag]));
        }
        
        // Get keys by tag
        $actualKeys = $this->transport->getKeysByTag($tag);
        foreach ($keys as $key) {
            $this->assertContains($key, $actualKeys);
        }
        
        // Cleanup
        $this->assertGreaterThan(0, $this->transport->invalidateTags([$tag]));
    }
    
    public function testInvalidateByTag(): void
    {
        $tag = 'invalidate-tag-' . uniqid();
        $key = 'invalidate:test:' . uniqid();
        
        // Put tagged key
        $this->assertTrue($this->transport->put($key, 'value', 300, [$tag]));
        $this->assertSame('value', $this->transport->get($key)['value']);
        
        // Invalidate by tag
        $this->assertGreaterThan(0, $this->transport->invalidateTags([$tag]));
        
        // Verify deletion
        $this->expectException(NotFoundException::class);
        $this->transport->get($key);
    }
    
    public function testInvalidateByKey(): void
    {
        $key = 'invalidate:key:' . uniqid();
        
        // Put key
        $this->assertTrue($this->transport->put($key, 'value', 300, ['test']));
        $this->assertSame('value', $this->transport->get($key)['value']);
        
        // Invalidate by key
        $this->assertGreaterThan(0, $this->transport->invalidateKeys([$key]));
        
        // Verify deletion
        $this->expectException(NotFoundException::class);
        $this->transport->get($key);
    }
    
    public function testStats(): void
    {
        $stats = $this->transport->getStats();
        $this->assertIsArray($stats);
        $this->assertArrayHasKey('items', $stats);
        $this->assertArrayHasKey('total_memory_usage', $stats);
    }
    
    public function testHealth(): void
    {
        $health = $this->transport->health();
        $this->assertIsArray($health);
        $this->assertArrayHasKey('status', $health);
        $this->assertSame('ok', $health['status']);
    }
    
    public function testSearch(): void
    {
        $prefix = 'search:http:' . uniqid() . ':';
        $keys = [
            $prefix . 'test1' => 'value1',
            $prefix . 'test2' => 'value2',
        ];
        
        // Put test data
        foreach ($keys as $key => $value) {
            $this->assertTrue($this->transport->put($key, $value, 300, ['search']));
        }
        
        // Search
        $results = $this->transport->search(['prefix' => $prefix]);
        $this->assertIsArray($results);
        $this->assertGreaterThanOrEqual(2, count($results['keys'] ?? []));
        
        // Cleanup
        foreach (array_keys($keys) as $key) {
            $this->transport->delete($key);
        }
    }
    
    public function testCleanupByTag(): void
    {
        // The server may be shared with other test suites, so this removes only its own keys instead of
        // calling flush(), which would empty the whole cache.
        $tag = 'http:test:cleanup:' . uniqid();
        $key = 'http:test:cleanup:key:' . uniqid();

        $this->assertTrue($this->transport->put($key, 'value', 300000, [$tag]));
        $this->assertSame('value', $this->transport->get($key)['value']);

        $this->assertSame(1, $this->transport->invalidateTags([$tag]));

        $this->expectException(NotFoundException::class);
        $this->transport->get($key);
    }

    /**
     * A local port that accepts connections and never answers, so requests to it time out.
     * (An unroutable address is not reliable for this: some networks refuse it at once.)
     * @return array{resource, string} the listening socket (keep it referenced) and its base URL
     */
    private function silentServer(): array
    {
        $server = stream_socket_server('tcp://127.0.0.1:0');
        $this->assertNotFalse($server);
        return [$server, 'http://' . stream_socket_get_name($server, false)];
    }

    public function testConnectionTimeout(): void
    {
        [$server, $url] = $this->silentServer();
        $transport = new HttpTransport(new Config([
            'base_url' => $url,
            'timeout_ms' => 300,
            'max_retries' => 0,
        ]));

        $this->expectException(TimeoutException::class);
        $transport->get('test-key');
    }

    public function testRetryLogic(): void
    {
        [$server, $url] = $this->silentServer();
        $transport = new HttpTransport(new Config([
            'base_url' => $url,
            'timeout_ms' => 300,
            'max_retries' => 2,
            'retry_delay_ms' => 50,
        ]));

        $start = microtime(true);

        try {
            $transport->get('test-key');
            $this->fail('Expected TimeoutException');
        } catch (TimeoutException $e) {
            // Initial attempt + 2 retries, each timing out after 0.3s
            $this->assertGreaterThan(0.9, microtime(true) - $start);
        }
    }

    public function testRefusedConnectionIsAConnectionException(): void
    {
        $transport = new HttpTransport(new Config(['base_url' => 'http://127.0.0.1:1', 'max_retries' => 0]));

        $this->expectException(ConnectionException::class);
        $transport->get('test-key');
    }
}
