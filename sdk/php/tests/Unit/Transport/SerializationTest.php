<?php declare(strict_types=1);

namespace TagCache\Tests\Unit\Transport;

use PHPUnit\Framework\TestCase;
use TagCache\Config;
use TagCache\Transport\HttpTransport;

/**
 * Tests the value encoding of HttpTransport: what is stored for each PHP type, and that it reads back unchanged.
 */
class SerializationTest extends TestCase
{
    /**
     * @param bool|string[] $allowedClasses
     */
    private function call(string $method, mixed $argument, bool $autoSerialize = true, bool|array $allowedClasses = false): mixed
    {
        $transport = new HttpTransport(new Config([
            'http' => ['base_url' => 'http://localhost:8888', 'serializer' => 'native', 'auto_serialize' => $autoSerialize],
            'cache' => ['allowed_classes' => $allowedClasses],
        ]));
        $reflection = new \ReflectionMethod($transport, $method);
        $reflection->setAccessible(true);
        return $reflection->invoke($transport, $argument);
    }

    public function testStoredForm(): void
    {
        $this->assertSame('hello world', $this->call('serializeValue', 'hello world'));
        $this->assertSame('__TC_NULL__', $this->call('serializeValue', null));
        $this->assertSame('__TC_TRUE__', $this->call('serializeValue', true));
        $this->assertSame('__TC_FALSE__', $this->call('serializeValue', false));
        $this->assertStringStartsWith('__TC_SERIALIZED__', $this->call('serializeValue', ['a' => 1]));
    }

    public function testRoundTrip(): void
    {
        foreach (['text', 42, -7, 3.5, true, false, null, [1, 'two', ['three' => 3]]] as $value) {
            $this->assertSame($value, $this->call('deserializeValue', $this->call('serializeValue', $value)));
        }
    }

    public function testObjectsAreNotInstantiatedByDefault(): void
    {
        $stored = $this->call('serializeValue', new \ArrayObject(['secret']));

        $restored = $this->call('deserializeValue', $stored);

        $this->assertInstanceOf(\__PHP_Incomplete_Class::class, $restored);
    }

    public function testOnlyAllowedClassesAreInstantiated(): void
    {
        $stored = $this->call('serializeValue', [new \ArrayObject(['kept']), new \SplStack()]);

        $restored = $this->call('deserializeValue', $stored, true, [\ArrayObject::class]);

        $this->assertEquals(new \ArrayObject(['kept']), $restored[0]);
        $this->assertInstanceOf(\__PHP_Incomplete_Class::class, $restored[1]);
    }

    public function testAutoSerializeDisabled(): void
    {
        $this->assertSame('hello', $this->call('serializeValue', 'hello', false));
        $this->expectException(\InvalidArgumentException::class);
        $this->call('serializeValue', ['not', 'a', 'string'], false);
    }
}
