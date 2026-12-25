package io.github.aminshamim.tagcache;

import com.google.gson.JsonObject;
import java.util.Collection;
import java.util.List;

/**
 * A query for {@link TagCache#search}: {@code new Search().prefix("user:").limit(100)}.
 * Filters left unset do not filter.
 *
 * <p>Immutable: each method returns a new instance.
 */
public final class Search {
    private final List<String> tagAny;
    private final List<String> tagAll;
    private final String prefix;
    private final String pattern;
    private final Integer limit;

    /** A query that matches every key. */
    public Search() {
        this(null, null, null, null, null);
    }

    private Search(List<String> tagAny, List<String> tagAll, String prefix, String pattern, Integer limit) {
        this.tagAny = tagAny;
        this.tagAll = tagAll;
        this.prefix = prefix;
        this.pattern = pattern;
        this.limit = limit;
    }

    /**
     * @param tags keys must carry at least one of these
     * @return a copy with this filter
     */
    public Search tagAny(String... tags) {
        return new Search(List.of(tags), tagAll, prefix, pattern, limit);
    }

    /**
     * @param tags keys must carry at least one of these
     * @return a copy with this filter
     */
    public Search tagAny(Collection<String> tags) {
        return new Search(List.copyOf(tags), tagAll, prefix, pattern, limit);
    }

    /**
     * @param tags keys must carry every one of these
     * @return a copy with this filter
     */
    public Search tagAll(String... tags) {
        return new Search(tagAny, List.of(tags), prefix, pattern, limit);
    }

    /**
     * @param tags keys must carry every one of these
     * @return a copy with this filter
     */
    public Search tagAll(Collection<String> tags) {
        return new Search(tagAny, List.copyOf(tags), prefix, pattern, limit);
    }

    /**
     * @param prefix keys must start with this text
     * @return a copy with this filter
     */
    public Search prefix(String prefix) {
        return new Search(tagAny, tagAll, prefix, pattern, limit);
    }

    /**
     * @param pattern keys must match this glob pattern ({@code *}, {@code ?})
     * @return a copy with this filter
     */
    public Search pattern(String pattern) {
        return new Search(tagAny, tagAll, prefix, pattern, limit);
    }

    /**
     * @param limit return at most this many entries
     * @return a copy with this limit
     */
    public Search limit(int limit) {
        return new Search(tagAny, tagAll, prefix, pattern, limit);
    }

    JsonObject toJson() {
        JsonObject body = new JsonObject();
        if (tagAny != null) {
            body.add("tag_any", TagCache.array(tagAny));
        }
        if (tagAll != null) {
            body.add("tag_all", TagCache.array(tagAll));
        }
        if (prefix != null) {
            body.addProperty("q", prefix);
        }
        if (pattern != null) {
            body.addProperty("pattern", pattern);
        }
        if (limit != null) {
            body.addProperty("limit", limit);
        }
        return body;
    }
}
