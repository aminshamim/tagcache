package io.github.aminshamim.tagcache;

import java.util.Objects;

/** Server counters. Immutable. Fields an older server does not report are zero / empty. */
public final class Stats {
    private final long hits;
    private final long misses;
    private final long puts;
    private final long invalidations;
    private final long items;
    private final long bytes;
    private final long tags;
    private final long evictions;
    private final long usedMemory;
    private final long maxMemory;
    private final double hitRatio;
    private final String evictionPolicy;

    /**
     * @param hits reads that found a key
     * @param misses reads that found nothing
     * @param puts writes
     * @param invalidations keys removed by deletes and invalidations
     * @param items keys currently stored
     * @param bytes bytes currently stored
     * @param tags distinct tags currently in use
     * @param evictions keys evicted to stay under the memory limit
     * @param usedMemory memory in use
     * @param maxMemory the memory limit in bytes
     * @param hitRatio hits divided by reads
     * @param evictionPolicy the eviction policy
     */
    public Stats(
            long hits,
            long misses,
            long puts,
            long invalidations,
            long items,
            long bytes,
            long tags,
            long evictions,
            long usedMemory,
            long maxMemory,
            double hitRatio,
            String evictionPolicy) {
        this.hits = hits;
        this.misses = misses;
        this.puts = puts;
        this.invalidations = invalidations;
        this.items = items;
        this.bytes = bytes;
        this.tags = tags;
        this.evictions = evictions;
        this.usedMemory = usedMemory;
        this.maxMemory = maxMemory;
        this.hitRatio = hitRatio;
        this.evictionPolicy = Objects.requireNonNull(evictionPolicy, "evictionPolicy");
    }

    /**
     * Reads that found a key.
     *
     * @return reads that found a key
     */
    public long getHits() {
        return hits;
    }

    /**
     * Reads that found nothing.
     *
     * @return reads that found nothing
     */
    public long getMisses() {
        return misses;
    }

    /**
     * Writes.
     *
     * @return writes
     */
    public long getPuts() {
        return puts;
    }

    /**
     * Keys removed by deletes and invalidations.
     *
     * @return keys removed by deletes and invalidations
     */
    public long getInvalidations() {
        return invalidations;
    }

    /**
     * Keys currently stored.
     *
     * @return keys currently stored
     */
    public long getItems() {
        return items;
    }

    /**
     * Bytes currently stored.
     *
     * @return bytes currently stored
     */
    public long getBytes() {
        return bytes;
    }

    /**
     * Distinct tags currently in use.
     *
     * @return distinct tags currently in use
     */
    public long getTags() {
        return tags;
    }

    /**
     * Keys evicted to stay under the memory limit.
     *
     * @return keys evicted to stay under the memory limit
     */
    public long getEvictions() {
        return evictions;
    }

    /**
     * Memory in use, in bytes.
     *
     * @return memory in use
     */
    public long getUsedMemory() {
        return usedMemory;
    }

    /**
     * The memory limit in bytes; 0 means unlimited.
     *
     * @return the memory limit in bytes
     */
    public long getMaxMemory() {
        return maxMemory;
    }

    /**
     * Hits divided by reads, between 0 and 1.
     *
     * @return hits divided by reads
     */
    public double getHitRatio() {
        return hitRatio;
    }

    /**
     * The eviction policy, e.g. {@code allkeys-lru}; empty when the server does not report it.
     *
     * @return the eviction policy
     */
    public String getEvictionPolicy() {
        return evictionPolicy;
    }

    @Override
    public boolean equals(Object other) {
        if (!(other instanceof Stats)) {
            return false;
        }
        Stats that = (Stats) other;
        return hits == that.hits
                && misses == that.misses
                && puts == that.puts
                && invalidations == that.invalidations
                && items == that.items
                && bytes == that.bytes
                && tags == that.tags
                && evictions == that.evictions
                && usedMemory == that.usedMemory
                && maxMemory == that.maxMemory
                && Double.compare(hitRatio, that.hitRatio) == 0
                && evictionPolicy.equals(that.evictionPolicy);
    }

    @Override
    public int hashCode() {
        return Objects.hash(
                hits, misses, puts, invalidations, items, bytes, tags, evictions, usedMemory, maxMemory,
                hitRatio, evictionPolicy);
    }

    @Override
    public String toString() {
        return "Stats{hits=" + hits
                + ", misses=" + misses
                + ", puts=" + puts
                + ", invalidations=" + invalidations
                + ", items=" + items
                + ", bytes=" + bytes
                + ", tags=" + tags
                + ", evictions=" + evictions
                + ", usedMemory=" + usedMemory
                + ", maxMemory=" + maxMemory
                + ", hitRatio=" + hitRatio
                + ", evictionPolicy=" + evictionPolicy
                + "}";
    }
}
