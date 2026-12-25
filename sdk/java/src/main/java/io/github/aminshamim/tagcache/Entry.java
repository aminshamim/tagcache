package io.github.aminshamim.tagcache;

import java.util.List;
import java.util.Objects;
import java.util.Optional;
import java.util.OptionalLong;

/** A stored key with its metadata. Immutable. */
public final class Entry {
    private final String key;
    private final String value;
    private final List<String> tags;
    private final Long ttlMs;
    private final Long createdMs;

    /**
     * @param key the key name
     * @param value the stored value, or null when not known
     * @param tags the key's tags
     * @param ttlMs milliseconds until the key expires, or null when it never does
     * @param createdMs when the key was written, as Unix time in milliseconds, or null
     */
    public Entry(String key, String value, List<String> tags, Long ttlMs, Long createdMs) {
        this.key = Objects.requireNonNull(key, "key");
        this.value = value;
        this.tags = List.copyOf(tags);
        this.ttlMs = ttlMs;
        this.createdMs = createdMs;
    }

    /**
     * The key name.
     *
     * @return the key
     */
    public String getKey() {
        return key;
    }

    /**
     * The stored value; empty in {@link TagCache#search} results.
     *
     * @return the value
     */
    public Optional<String> getValue() {
        return Optional.ofNullable(value);
    }

    /**
     * The key's tags, as an unmodifiable list.
     *
     * @return the tags
     */
    public List<String> getTags() {
        return tags;
    }

    /**
     * Milliseconds until the key expires; empty when it never does.
     *
     * @return the remaining lifetime
     */
    public OptionalLong getTtlMs() {
        return optional(ttlMs);
    }

    /**
     * When the key was written, as Unix time in milliseconds.
     *
     * @return the creation time, when the server reports it
     */
    public OptionalLong getCreatedMs() {
        return optional(createdMs);
    }

    private static OptionalLong optional(Long number) {
        return number == null ? OptionalLong.empty() : OptionalLong.of(number);
    }

    @Override
    public boolean equals(Object other) {
        if (!(other instanceof Entry)) {
            return false;
        }
        Entry that = (Entry) other;
        return key.equals(that.key)
                && Objects.equals(value, that.value)
                && tags.equals(that.tags)
                && Objects.equals(ttlMs, that.ttlMs)
                && Objects.equals(createdMs, that.createdMs);
    }

    @Override
    public int hashCode() {
        return Objects.hash(key, value, tags, ttlMs, createdMs);
    }

    @Override
    public String toString() {
        return "Entry{key=" + key + ", value=" + value + ", tags=" + tags + ", ttlMs=" + ttlMs + ", createdMs=" + createdMs + "}";
    }
}
