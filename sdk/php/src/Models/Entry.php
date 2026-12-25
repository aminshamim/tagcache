<?php declare(strict_types=1);

namespace TagCache\Models;

/**
 * A stored key with its metadata, as returned by Client::getEntry().
 */
final class Entry
{
    /**
     * @param string[] $tags
     * @param int|null $ttlMs time remaining in milliseconds; null = never expires
     * @param int|null $createdMs Unix time in milliseconds
     */
    public function __construct(
        public readonly string $key,
        public readonly ?string $value = null,
        public readonly array $tags = [],
        public readonly ?int $ttlMs = null,
        public readonly ?int $createdMs = null,
    ) {}
}
