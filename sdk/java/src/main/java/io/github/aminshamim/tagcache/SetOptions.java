package io.github.aminshamim.tagcache;

import java.time.Duration;
import java.util.Collection;
import java.util.List;

/**
 * Optional tags and lifetime for {@code set}, {@code add}, {@code increment} and {@code decrement}:
 * {@code new SetOptions().tags("users", "tenant:7").ttl(Duration.ofMinutes(1))}.
 *
 * <p>Immutable: each method returns a new instance.
 */
public final class SetOptions {
    final List<String> tags; // null = not given
    final Duration ttl; // null = not given

    /** No tags, server-default lifetime. */
    public SetOptions() {
        this(null, null);
    }

    private SetOptions(List<String> tags, Duration ttl) {
        this.tags = tags;
        this.ttl = ttl;
    }

    /**
     * Sets the tags. Left unset, {@code set}/{@code add} store no tags and
     * {@code increment}/{@code decrement} keep the key's current tags.
     *
     * @param tags the key's tags
     * @return a copy with these tags
     */
    public SetOptions tags(String... tags) {
        return new SetOptions(List.of(tags), ttl);
    }

    /**
     * Sets the tags from a collection.
     *
     * @param tags the key's tags
     * @return a copy with these tags
     * @see #tags(String...)
     */
    public SetOptions tags(Collection<String> tags) {
        return new SetOptions(List.copyOf(tags), ttl);
    }

    /**
     * Sets how long the key lives; sent as whole milliseconds, rounded up to at least 1.
     * Left unset, the server default applies (normally: never expires).
     *
     * @param ttl the lifetime
     * @return a copy with this lifetime
     */
    public SetOptions ttl(Duration ttl) {
        return new SetOptions(tags, ttl);
    }
}
