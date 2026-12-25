package io.github.aminshamim.tagcache;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParseException;
import com.google.gson.JsonParser;
import java.io.IOException;
import java.net.URI;
import java.net.URLEncoder;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpRequest.BodyPublishers;
import java.net.http.HttpResponse;
import java.net.http.HttpResponse.BodyHandlers;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Base64;
import java.util.Collection;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Optional;
import java.util.function.Function;

/**
 * A connection to one TagCache server.
 *
 * <pre>{@code
 * TagCache cache = TagCache.builder().url("http://127.0.0.1:8888").basicAuth("admin", "password").build();
 * cache.set("user:42", "{\"name\":\"Ada\"}", new SetOptions().tags("users", "tenant:7").ttl(Duration.ofMinutes(1)));
 * cache.get("user:42");             // Optional["{\"name\":\"Ada\"}"], empty when missing
 * cache.invalidateTag("tenant:7");  // removes every key tagged tenant:7
 * }</pre>
 *
 * <p>Values are strings and are never parsed: storing {@code "42"} returns {@code "42"}.
 * Every method blocks, and throws a {@link TagCacheException} when the request fails; a missing
 * key is never an error. Instances are immutable and safe to share between threads; they reuse
 * connections and hold nothing that needs closing.
 */
public final class TagCache {
    private static final SetOptions NO_OPTIONS = new SetOptions();

    private final HttpClient http;
    private final String base;
    private final String authorization; // null = no credentials
    private final Duration timeout;

    private TagCache(Builder builder) {
        URI uri;
        try {
            uri = URI.create(builder.url);
        } catch (IllegalArgumentException malformed) {
            uri = URI.create("");
        }
        if (uri.getHost() == null || !("http".equals(uri.getScheme()) || "https".equals(uri.getScheme()))) {
            throw new IllegalArgumentException("url must look like http://host:port, got " + builder.url);
        }
        if (builder.timeout.isZero() || builder.timeout.isNegative()) {
            throw new IllegalArgumentException("timeout must be positive, got " + builder.timeout);
        }
        base = builder.url.replaceAll("/+$", "");
        authorization = builder.token != null ? builder.token : builder.basic;
        timeout = builder.timeout;
        // HTTP/1.1 only: over plain http the default would attempt an h2c upgrade on every new connection.
        http = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).connectTimeout(timeout).build();
    }

    /**
     * Starts configuring a client.
     *
     * @return a builder with the default URL, no credentials and a 5 second timeout
     */
    public static Builder builder() {
        return new Builder();
    }

    /** Configures a {@link TagCache}; start with {@link TagCache#builder()}. */
    public static final class Builder {
        private String url = "http://127.0.0.1:8888";
        private String basic;
        private String token;
        private Duration timeout = Duration.ofSeconds(5);

        private Builder() {}

        /**
         * Base URL of the server. Default {@code http://127.0.0.1:8888}; a trailing {@code /} is ignored.
         *
         * @param url the base URL
         * @return this builder
         */
        public Builder url(String url) {
            this.url = Objects.requireNonNull(url, "url");
            return this;
        }

        /**
         * Sends HTTP Basic auth on every request.
         *
         * @param username the user name
         * @param password the password
         * @return this builder
         */
        public Builder basicAuth(String username, String password) {
            String credentials = Objects.requireNonNull(username, "username") + ":" + Objects.requireNonNull(password, "password");
            basic = "Basic " + Base64.getEncoder().encodeToString(credentials.getBytes(StandardCharsets.UTF_8));
            return this;
        }

        /**
         * Sends {@code Authorization: Bearer <token>} on every request, instead of Basic auth.
         *
         * @param token the bearer token
         * @return this builder
         */
        public Builder token(String token) {
            this.token = "Bearer " + Objects.requireNonNull(token, "token");
            return this;
        }

        /**
         * Time allowed per request, covering connect and read. Default 5 seconds.
         *
         * @param timeout the time allowed
         * @return this builder
         */
        public Builder timeout(Duration timeout) {
            this.timeout = Objects.requireNonNull(timeout, "timeout");
            return this;
        }

        /**
         * Creates the client. Does not contact the server.
         *
         * @return the client
         * @throws IllegalArgumentException unless the URL looks like {@code http://host:port} and the timeout is positive
         */
        public TagCache build() {
            return new TagCache(this);
        }
    }

    // ---- writing ------------------------------------------------------------------------

    /**
     * Stores {@code value} under {@code key} without tags, replacing what was there.
     *
     * @param key the key
     * @param value the value
     */
    public void set(String key, String value) {
        set(key, value, NO_OPTIONS);
    }

    /**
     * Stores {@code value} under {@code key} with tags and/or a lifetime, replacing what was there.
     *
     * @param key the key
     * @param value the value
     * @param options tags and lifetime
     */
    public void set(String key, String value, SetOptions options) {
        post("/put", writeBody(key, value, options), data -> data);
    }

    /**
     * Stores {@code value} only if {@code key} does not exist.
     *
     * @param key the key
     * @param value the value
     * @return true if it was stored, false if the key already existed
     */
    public boolean add(String key, String value) {
        return add(key, value, NO_OPTIONS);
    }

    /**
     * Stores {@code value}, with tags and/or a lifetime, only if {@code key} does not exist.
     *
     * @param key the key
     * @param value the value
     * @param options tags and lifetime
     * @return true if it was stored, false if the key already existed
     */
    public boolean add(String key, String value, SetOptions options) {
        return post("/add", writeBody(key, value, options), data -> data.get("added").getAsBoolean());
    }

    /**
     * Adds 1 to a counter, creating it when missing.
     *
     * @param key the key
     * @return the new value
     * @throws InvalidRequestException when the stored value is not an integer
     */
    public long increment(String key) {
        return increment(key, 1);
    }

    /**
     * Adds {@code by} to a counter, creating it at {@code by} when missing.
     *
     * @param key the key
     * @param by the amount to add
     * @return the new value
     * @throws InvalidRequestException when the stored value is not an integer
     */
    public long increment(String key, long by) {
        return increment(key, by, NO_OPTIONS);
    }

    /**
     * Adds {@code by} to a counter; tags and lifetime, when set in {@code options}, replace the key's.
     *
     * @param key the key
     * @param by the amount to add
     * @param options tags and lifetime to replace the key's with
     * @return the new value
     * @throws InvalidRequestException when the stored value is not an integer
     */
    public long increment(String key, long by, SetOptions options) {
        return count("/incr", key, by, options);
    }

    /**
     * Subtracts 1 from a counter, creating it when missing.
     *
     * @param key the key
     * @return the new value
     * @throws InvalidRequestException when the stored value is not an integer
     */
    public long decrement(String key) {
        return decrement(key, 1);
    }

    /**
     * Subtracts {@code by} from a counter, creating it when missing.
     *
     * @param key the key
     * @param by the amount to subtract
     * @return the new value
     * @throws InvalidRequestException when the stored value is not an integer
     */
    public long decrement(String key, long by) {
        return decrement(key, by, NO_OPTIONS);
    }

    /**
     * Subtracts {@code by} from a counter; tags and lifetime, when set in {@code options}, replace the key's.
     *
     * @param key the key
     * @param by the amount to subtract
     * @param options tags and lifetime to replace the key's with
     * @return the new value
     * @throws InvalidRequestException when the stored value is not an integer
     */
    public long decrement(String key, long by, SetOptions options) {
        return count("/decr", key, by, options);
    }

    // ---- reading ------------------------------------------------------------------------

    /**
     * The value stored under {@code key}.
     *
     * @param key the key
     * @return the value, or empty when the key does not exist
     */
    public Optional<String> get(String key) {
        return call("GET", "/get/" + segment(key), null, data -> Optional.ofNullable(string(data, "value")));
    }

    /**
     * The value with its tags, remaining lifetime and creation time.
     *
     * @param key the key
     * @return the entry, or empty when the key does not exist
     */
    public Optional<Entry> getEntry(String key) {
        return call("GET", "/keys/" + segment(key) + "?raw=true", null,
                data -> "not_found".equals(string(data, "error")) ? Optional.empty() : Optional.of(entry(data)));
    }

    /**
     * Values for the keys that exist; missing keys are left out.
     *
     * @param keys the keys to look up
     * @return key to value, in the order the server returned them
     */
    public Map<String, String> getMany(Collection<String> keys) {
        return post("/keys/bulk/get", keysBody(keys, true), data -> {
            Map<String, String> values = new LinkedHashMap<>();
            for (JsonElement item : list(data, "items")) {
                values.put(string(item.getAsJsonObject(), "key"), string(item.getAsJsonObject(), "value"));
            }
            return values;
        });
    }

    /**
     * Names of the keys carrying {@code tag}.
     *
     * @param tag the tag
     * @return the key names, in no particular order
     */
    public List<String> keysByTag(String tag) {
        return keysByTagPath("/keys-by-tag?tag=" + encode(tag));
    }

    /**
     * Names of the keys carrying {@code tag}, at most {@code limit} of them.
     *
     * @param tag the tag
     * @param limit the most names to return
     * @return the key names, in no particular order
     */
    public List<String> keysByTag(String tag, int limit) {
        return keysByTagPath("/keys-by-tag?tag=" + encode(tag) + "&limit=" + limit);
    }

    /**
     * Finds keys by tags, key prefix or glob pattern.
     *
     * @param query the filters
     * @return the matching entries, without values
     */
    public List<Entry> search(Search query) {
        return post("/search", query.toJson(), data -> {
            List<Entry> entries = new ArrayList<>();
            for (JsonElement item : list(data, "keys")) {
                entries.add(entry(item.getAsJsonObject()));
            }
            return entries;
        });
    }

    // ---- removing -----------------------------------------------------------------------

    /**
     * Removes one key.
     *
     * @param key the key
     * @return true if it existed
     */
    public boolean delete(String key) {
        JsonObject body = new JsonObject();
        body.addProperty("key", checkKey(key));
        return post("/invalidate-key", body, data -> data.get("success").getAsBoolean());
    }

    /**
     * Removes several keys.
     *
     * @param keys the keys
     * @return how many existed
     */
    public int deleteMany(Collection<String> keys) {
        return post("/invalidate/keys", keysBody(keys, false), TagCache::removed);
    }

    /**
     * Removes every key carrying {@code tag}.
     *
     * @param tag the tag
     * @return how many keys were removed
     */
    public int invalidateTag(String tag) {
        JsonObject body = new JsonObject();
        body.addProperty("tag", Objects.requireNonNull(tag, "tag"));
        return post("/invalidate-tag", body, TagCache::removed);
    }

    /**
     * Removes the keys carrying any of {@code tags} ({@link TagMatch#ANY}) or all of them ({@link TagMatch#ALL}).
     *
     * @param tags the tags
     * @param match whether one tag is enough or every tag is needed
     * @return how many keys were removed
     */
    public int invalidateTags(Collection<String> tags, TagMatch match) {
        JsonObject body = new JsonObject();
        body.add("tags", array(tags));
        body.addProperty("mode", match == TagMatch.ALL ? "all" : "any");
        return post("/invalidate/tags", body, TagCache::removed);
    }

    /**
     * Removes everything on the server.
     *
     * @return how many keys were removed
     */
    public int flush() {
        return post("/flush", null, TagCache::removed);
    }

    // ---- server -------------------------------------------------------------------------

    /**
     * Hit/miss counters, item count and memory figures.
     *
     * @return the counters
     */
    public Stats stats() {
        return call("GET", "/stats", null, data -> new Stats(
                number(data, "hits"), number(data, "misses"), number(data, "puts"), number(data, "invalidations"),
                number(data, "items"), number(data, "bytes"), number(data, "tags"), number(data, "evictions"),
                number(data, "used_memory"), number(data, "max_memory"),
                data.has("hit_ratio") && !data.get("hit_ratio").isJsonNull() ? data.get("hit_ratio").getAsDouble() : 0.0,
                Objects.requireNonNullElse(string(data, "eviction_policy"), "")));
    }

    /**
     * Whether the server is up. Needs no credentials and never throws for an unreachable server.
     *
     * @return true when the server answers that it is healthy
     */
    public boolean health() {
        try {
            return call("GET", "/health", null, data -> "ok".equals(string(data, "status")));
        } catch (TagCacheException unreachable) {
            return false;
        }
    }

    @Override
    public String toString() {
        return "TagCache{url=" + base + "}"; // never the credentials
    }

    // ---- plumbing -----------------------------------------------------------------------

    private List<String> keysByTagPath(String path) {
        return call("GET", path, null, data -> {
            List<String> keys = new ArrayList<>();
            for (JsonElement key : list(data, "keys")) {
                keys.add(key.getAsString());
            }
            return keys;
        });
    }

    private long count(String path, String key, long by, SetOptions options) {
        JsonObject body = new JsonObject();
        body.addProperty("key", checkKey(key));
        body.addProperty("by", by);
        // Only sent when given: when present they replace the key's tags and lifetime.
        if (options.tags != null) {
            body.add("tags", array(options.tags));
        }
        if (options.ttl != null) {
            body.addProperty("ttl_ms", ttlMs(options.ttl));
        }
        return post(path, body, data -> data.get("value").getAsLong());
    }

    private <T> T post(String path, JsonObject body, Function<JsonObject, T> decoder) {
        return call("POST", path, body, decoder);
    }

    /** Sends one request, maps the reply onto the contract's error kinds and decodes it. */
    private <T> T call(String method, String path, JsonObject body, Function<JsonObject, T> decoder) {
        HttpRequest.Builder request = HttpRequest.newBuilder(URI.create(base + path))
                .timeout(timeout)
                .header("Accept", "application/json")
                .method(method, body == null ? BodyPublishers.noBody() : BodyPublishers.ofString(body.toString()));
        if (body != null) {
            request.header("Content-Type", "application/json");
        }
        if (authorization != null) {
            request.header("Authorization", authorization);
        }

        HttpResponse<String> response;
        try {
            response = http.send(request.build(), BodyHandlers.ofString(StandardCharsets.UTF_8));
        } catch (IOException failure) {
            throw new ConnectionException("cannot reach TagCache at " + base + ": " + failure, failure);
        } catch (InterruptedException interrupted) {
            Thread.currentThread().interrupt();
            throw new ConnectionException("interrupted while waiting for TagCache", interrupted);
        }
        int status = response.statusCode();
        String text = response.body();
        boolean success = status >= 200 && status < 300;

        if (status == 401) {
            throw new UnauthorizedException();
        }
        JsonObject data = parse(text);
        if (data == null) {
            if (success) {
                throw new ConnectionException("expected a JSON object from " + path + ", got: " + truncate(text), null);
            }
            throw new ServerException(status, text);
        }
        if (status == 400 || (success && isFalse(data.get("ok")))) {
            throw new InvalidRequestException(Objects.requireNonNullElse(string(data, "error"), "invalid_request"));
        }
        if (!success) {
            throw new ServerException(status, text);
        }
        try {
            return decoder.apply(data);
        } catch (RuntimeException unexpected) { // a field is missing or has the wrong type
            throw new ConnectionException("unexpected reply from " + path + ": " + truncate(text), unexpected);
        }
    }

    /** The reply as a JSON object (empty for an empty reply), or null when it is anything else. */
    private static JsonObject parse(String text) {
        if (text.isEmpty()) {
            return new JsonObject();
        }
        try {
            JsonElement parsed = JsonParser.parseString(text);
            return parsed.isJsonObject() ? parsed.getAsJsonObject() : null;
        } catch (JsonParseException notJson) {
            return null;
        }
    }

    private static String truncate(String text) {
        return text.substring(0, Math.min(200, text.length()));
    }

    private static boolean isFalse(JsonElement element) {
        return element != null && element.isJsonPrimitive() && element.getAsJsonPrimitive().isBoolean() && !element.getAsBoolean();
    }

    /** The string at {@code data[name]}; null when missing or JSON null. */
    private static String string(JsonObject data, String name) {
        JsonElement element = data.get(name);
        return element == null || element.isJsonNull() ? null : element.getAsString();
    }

    /** The integer at {@code data[name]}; null when missing or JSON null. */
    private static Long optionalNumber(JsonObject data, String name) {
        JsonElement element = data.get(name);
        return element == null || element.isJsonNull() ? null : Long.valueOf(element.getAsLong());
    }

    private static long number(JsonObject data, String name) {
        Long number = optionalNumber(data, name);
        return number == null ? 0 : number;
    }

    /** The array at {@code data[name]}; empty when missing or JSON null. */
    private static JsonArray list(JsonObject data, String name) {
        JsonElement element = data.get(name);
        return element == null || element.isJsonNull() ? new JsonArray() : element.getAsJsonArray();
    }

    private static int removed(JsonObject data) {
        return Math.toIntExact(number(data, "count"));
    }

    private static Entry entry(JsonObject data) {
        List<String> tags = new ArrayList<>();
        for (JsonElement tag : list(data, "tags")) {
            tags.add(tag.getAsString());
        }
        return new Entry(string(data, "key"), string(data, "value"), tags, optionalNumber(data, "ttl_ms"), optionalNumber(data, "created_ms"));
    }

    static JsonArray array(Collection<String> items) {
        JsonArray array = new JsonArray();
        for (String item : items) {
            array.add(Objects.requireNonNull(item, "item"));
        }
        return array;
    }

    private static JsonObject keysBody(Collection<String> keys, boolean raw) {
        JsonObject body = new JsonObject();
        body.add("keys", array(keys));
        if (raw) {
            body.addProperty("raw", true);
        }
        return body;
    }

    private static JsonObject writeBody(String key, String value, SetOptions options) {
        JsonObject body = new JsonObject();
        body.addProperty("key", checkKey(key));
        body.addProperty("value", Objects.requireNonNull(value, "value"));
        body.add("tags", array(options.tags == null ? List.of() : options.tags));
        if (options.ttl != null) {
            body.addProperty("ttl_ms", ttlMs(options.ttl));
        }
        return body;
    }

    /** An empty key cannot be checked by the server: an empty path segment hits a different route. */
    private static String checkKey(String key) {
        if (key.isEmpty()) {
            throw new InvalidRequestException("empty_key");
        }
        return key;
    }

    private static String segment(String key) {
        return encode(checkKey(key));
    }

    /**
     * {@code text} percent-encoded as one URL path segment (also valid as a query value).
     * URLEncoder does form encoding, which differs in one way that matters: a space becomes "+",
     * and a "+" in a path is a literal plus. Literal pluses are already "%2B" at that point.
     */
    static String encode(String text) {
        return URLEncoder.encode(text, StandardCharsets.UTF_8).replace("+", "%20");
    }

    /** Whole milliseconds, rounded up to at least 1; a lifetime too long to count is the longest one. */
    static long ttlMs(Duration ttl) {
        try {
            long millis = ttl.toMillis();
            return Math.max(1, ttl.getNano() % 1_000_000 == 0 ? millis : Math.addExact(millis, 1));
        } catch (ArithmeticException tooLong) {
            return Long.MAX_VALUE;
        }
    }
}
