package io.github.aminshamim.tagcache;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.google.gson.JsonParser;
import com.sun.net.httpserver.HttpServer;
import java.io.IOException;
import java.net.InetSocketAddress;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.time.temporal.ChronoUnit;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Set;
import java.util.stream.Collectors;
import java.util.stream.IntStream;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

/** Conformance tests (the checklist in sdk/README.md). They need a running server; see README.md. */
class ConformanceTest {
    private static final String URL = env("TAGCACHE_URL", "http://127.0.0.1:8888");
    private static final String USERNAME = env("TAGCACHE_USERNAME", "admin");
    private static final String PASSWORD = env("TAGCACHE_PASSWORD", "password");
    private static final String P = "sdktest:java:"; // every key and tag these tests touch starts with this
    private static final String UNREACHABLE = "http://127.0.0.1:1";

    private final TagCache cache = TagCache.builder().url(URL).basicAuth(USERNAME, PASSWORD).build();

    private static String env(String name, String fallback) {
        return System.getenv().getOrDefault(name, fallback);
    }

    private static TagCache unreachable() {
        return TagCache.builder().url(UNREACHABLE).timeout(Duration.ofSeconds(1)).build();
    }

    @BeforeEach
    @AfterEach
    void removeTestKeys() {
        cache.deleteMany(foundKeys(new Search().prefix(P).limit(10_000)));
    }

    private Set<String> foundKeys(Search query) {
        return cache.search(query).stream().map(Entry::getKey).collect(Collectors.toSet());
    }

    private void setTagged(String name, String... tags) {
        cache.set(P + name, "x", new SetOptions().tags(tags));
    }

    private Set<String> existing(String... names) {
        return cache.getMany(List.of(names).stream().map(P::concat).collect(Collectors.toList())).keySet();
    }

    @Test
    void t01_valuesAreReturnedUnchanged() {
        for (String value : List.of("hello", "42", "{\"a\":1}", "", "línea\n2")) {
            cache.set(P + "v", value);
            assertEquals(Optional.of(value), cache.get(P + "v"));
        }
    }

    @Test
    void t02_missingKey() {
        assertEquals(Optional.empty(), cache.get(P + "missing"));
        assertFalse(cache.delete(P + "missing"));
    }

    @Test
    void t03_awkwardKey() {
        String key = P + "a/b c?d#e=ü%41+f";
        cache.set(key, "x", new SetOptions().tags(P + "awkward"));
        assertEquals(Optional.of("x"), cache.get(key));
        assertEquals(key, cache.getEntry(key).orElseThrow().getKey());
        assertEquals(List.of(key), cache.keysByTag(P + "awkward"));
        // The same key with the "+" read as a space, or the "%41" as "A", is a different key.
        assertEquals(Optional.empty(), cache.get(key.replace('+', ' ')));
        assertEquals(Optional.empty(), cache.get(key.replace("%41", "A")));
        assertTrue(cache.delete(key));
        assertEquals(Optional.empty(), cache.get(key));
    }

    @Test
    void t03_keysAreEncodedAsOnePathSegment() {
        assertEquals("a%2Fb%20c%3Fd%23e%3D%C3%BC%2541%2Bf-._", TagCache.encode("a/b c?d#e=ü%41+f-._"));
    }

    @Test
    void t04_add() {
        assertTrue(cache.add(P + "once", "first"));
        assertFalse(cache.add(P + "once", "second"));
        assertEquals(Optional.of("first"), cache.get(P + "once"));
    }

    @Test
    void t05_counters() {
        assertEquals(1, cache.increment(P + "n"));
        assertEquals(11, cache.increment(P + "n", 10));
        assertEquals(7, cache.decrement(P + "n", 4));
        assertEquals(6, cache.decrement(P + "n"));
        cache.set(P + "word", "abc");
        assertThrows(InvalidRequestException.class, () -> cache.increment(P + "word"));
    }

    @Test
    void t05_counterOptionsReplaceTagsAndLifetimeOnlyWhenGiven() {
        cache.increment(P + "n", 1, new SetOptions().tags(P + "counters").ttl(Duration.ofMinutes(1)));
        cache.increment(P + "n");
        Entry kept = cache.getEntry(P + "n").orElseThrow();
        assertEquals(List.of(P + "counters"), kept.getTags());
        assertTrue(kept.getTtlMs().isPresent());
        assertEquals(1, cache.decrement(P + "n", 1, new SetOptions().tags(P + "other")));
        assertEquals(List.of(P + "other"), cache.getEntry(P + "n").orElseThrow().getTags());
    }

    @Test
    void t06_ttl() throws InterruptedException {
        cache.set(P + "ttl", "x", new SetOptions().ttl(Duration.ofSeconds(60)));
        long remaining = cache.getEntry(P + "ttl").orElseThrow().getTtlMs().orElseThrow();
        assertTrue(0 < remaining && remaining <= 60_000, "remaining: " + remaining);
        cache.set(P + "forever", "x");
        assertTrue(cache.getEntry(P + "forever").orElseThrow().getTtlMs().isEmpty());
        cache.set(P + "brief", "x", new SetOptions().ttl(Duration.ofMillis(50)));
        Thread.sleep(200);
        assertEquals(Optional.empty(), cache.get(P + "brief"));
    }

    @Test
    void t06_ttlRoundsUpToAtLeastOneMillisecond() {
        assertEquals(1, TagCache.ttlMs(Duration.ZERO));
        assertEquals(1, TagCache.ttlMs(Duration.ofNanos(1)));
        assertEquals(2, TagCache.ttlMs(Duration.ofNanos(1_500_000)));
        assertEquals(60_000, TagCache.ttlMs(Duration.ofSeconds(60)));
        assertEquals(Long.MAX_VALUE, TagCache.ttlMs(ChronoUnit.FOREVER.getDuration()));
    }

    @Test
    void t07_getEntry() {
        cache.set(P + "e", "42", new SetOptions().tags(P + "t1", P + "t2"));
        Entry entry = cache.getEntry(P + "e").orElseThrow();
        assertEquals(P + "e", entry.getKey());
        assertEquals(Optional.of("42"), entry.getValue());
        assertEquals(Set.of(P + "t1", P + "t2"), Set.copyOf(entry.getTags()));
        assertTrue(entry.getCreatedMs().orElseThrow() > 0);
        assertEquals(Optional.empty(), cache.getEntry(P + "missing"));
    }

    @Test
    void t07_entriesAndStatsAreValues() {
        Entry entry = new Entry("k", "v", List.of("t"), 5L, null);
        assertEquals(entry, new Entry("k", "v", List.of("t"), 5L, null));
        assertEquals(entry.hashCode(), new Entry("k", "v", List.of("t"), 5L, null).hashCode());
        assertNotEquals(entry, new Entry("k", null, List.of("t"), 5L, null));
        assertEquals("Entry{key=k, value=v, tags=[t], ttlMs=5, createdMs=null}", entry.toString());
        assertThrows(UnsupportedOperationException.class, () -> entry.getTags().add("u"));

        Stats stats = new Stats(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 0.5, "allkeys-lru");
        assertEquals(stats, new Stats(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 0.5, "allkeys-lru"));
        assertEquals(stats.hashCode(), new Stats(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 0.5, "allkeys-lru").hashCode());
        assertNotEquals(stats, new Stats(1, 2, 3, 4, 5, 6, 7, 8, 9, 11, 0.5, "allkeys-lru"));
        assertTrue(stats.toString().startsWith("Stats{hits=1, misses=2, "), stats.toString());
    }

    @Test
    void t08_getMany() {
        cache.set(P + "m1", "1");
        cache.set(P + "m2", "{\"b\":2}");
        assertEquals(
                Map.of(P + "m1", "1", P + "m2", "{\"b\":2}"),
                cache.getMany(List.of(P + "m1", P + "m2", P + "missing")));
    }

    @Test
    void t09_deleteMany() {
        cache.set(P + "d1", "x");
        cache.set(P + "d2", "x");
        assertEquals(2, cache.deleteMany(List.of(P + "d1", P + "d2", P + "missing")));
    }

    @Test
    void t10_invalidateTag() {
        setTagged("a", P + "red");
        setTagged("b", P + "red", P + "blue");
        setTagged("c", P + "blue");
        assertEquals(2, cache.invalidateTag(P + "red"));
        assertEquals(Set.of(P + "c"), existing("a", "b", "c"));
    }

    @Test
    void t11_invalidateTags() {
        Runnable fill = () -> {
            setTagged("a", P + "red");
            setTagged("b", P + "red", P + "blue");
            setTagged("c", P + "green");
        };
        fill.run();
        assertEquals(1, cache.invalidateTags(List.of(P + "red", P + "blue"), TagMatch.ALL));
        assertEquals(Set.of(P + "a", P + "c"), existing("a", "b", "c"));
        fill.run();
        assertEquals(2, cache.invalidateTags(List.of(P + "red", P + "blue"), TagMatch.ANY));
        assertEquals(Set.of(P + "c"), existing("a", "b", "c"));
    }

    @Test
    void t12_keysByTag() {
        for (String name : List.of("a", "b", "c")) {
            setTagged(name, P + "group");
        }
        assertEquals(Set.of(P + "a", P + "b", P + "c"), Set.copyOf(cache.keysByTag(P + "group")));
        assertEquals(2, cache.keysByTag(P + "group", 2).size());
    }

    @Test
    void t13_search() {
        setTagged("s:1", P + "red");
        setTagged("s:2", P + "red", P + "blue");
        setTagged("other", P + "blue");
        assertEquals(Set.of(P + "other", P + "s:1", P + "s:2"), foundKeys(new Search().tagAny(P + "red", P + "blue")));
        assertEquals(Set.of(P + "s:2"), foundKeys(new Search().tagAll(List.of(P + "red", P + "blue"))));
        assertEquals(Set.of(P + "s:1", P + "s:2"), foundKeys(new Search().prefix(P + "s:")));
        assertEquals(Set.of(P + "s:1", P + "s:2"), foundKeys(new Search().pattern(P + "s:?")));
        assertEquals(1, cache.search(new Search().prefix(P + "s:").limit(1)).size());
        Entry found = cache.search(new Search().tagAll(P + "red", P + "blue")).get(0);
        assertEquals(Optional.empty(), found.getValue());
        assertEquals(Set.of(P + "blue", P + "red"), Set.copyOf(found.getTags()));
    }

    @Test
    void t14_stats() {
        cache.set(P + "counted", "x");
        Stats stats = cache.stats();
        assertTrue(stats.getItems() >= 1);
        assertTrue(stats.getPuts() >= 1);
        assertTrue(0.0 <= stats.getHitRatio() && stats.getHitRatio() <= 1.0);
    }

    @Test
    void t15_health() {
        assertTrue(cache.health());
        assertTrue(TagCache.builder().url(URL + "/").build().health(), "no credentials, trailing slash");
        assertFalse(unreachable().health());
    }

    @Test
    void t16_errors() {
        TagCache wrongPassword = TagCache.builder().url(URL).basicAuth(USERNAME, "wrong-" + PASSWORD).build();
        assertThrows(UnauthorizedException.class, () -> wrongPassword.get(P + "x"));
        assertThrows(ConnectionException.class, () -> unreachable().get(P + "x"));
        assertEquals("empty_key", assertThrows(InvalidRequestException.class, () -> cache.get("")).getCode());
        assertThrows(IllegalArgumentException.class, () -> TagCache.builder().url("localhost:8888").build());
        assertTrue(TagCacheException.class.isAssignableFrom(ConnectionException.class));
    }

    @Test
    void t16_repliesThatAreNotTheExpectedJson() throws IOException {
        // The server answers unknown routes with its admin page: a 200 that is not JSON.
        TagCache wrongPath = TagCache.builder().url(URL + "/sdktest-no-such-path").basicAuth(USERNAME, PASSWORD).build();
        assertThrows(ConnectionException.class, wrongPath::stats);
        assertFalse(wrongPath.health());

        // A real server does not fail on demand, so a stub plays the broken one.
        Map<String, String> replies = Map.of("/stats", "busy", "/get/k", "{\"value\":{}}");
        HttpServer stub = HttpServer.create(new InetSocketAddress("127.0.0.1", 0), 0);
        stub.createContext("/", exchange -> {
            byte[] reply = replies.get(exchange.getRequestURI().getPath()).getBytes(StandardCharsets.UTF_8);
            exchange.sendResponseHeaders(reply[0] == '{' ? 200 : 503, reply.length);
            exchange.getResponseBody().write(reply);
            exchange.close();
        });
        stub.start();
        try {
            TagCache broken = TagCache.builder().url("http://127.0.0.1:" + stub.getAddress().getPort()).build();
            ServerException raised = assertThrows(ServerException.class, broken::stats);
            assertEquals(503, raised.getStatus());
            assertEquals("HTTP 503: busy", raised.getMessage());
            assertThrows(ConnectionException.class, () -> broken.get("k"));
        } finally {
            stub.stop(0);
        }
    }

    @Test
    void t19_oneClientIsSharedBetweenThreads() {
        List<Integer> numbers = IntStream.range(0, 64).boxed().collect(Collectors.toList());
        numbers.parallelStream().forEach(n -> cache.set(P + "thread:" + n, "value " + n));
        numbers.parallelStream().forEach(n -> assertEquals(Optional.of("value " + n), cache.get(P + "thread:" + n)));
    }

    @Test
    void t17_keyTooLong() {
        InvalidRequestException raised =
                assertThrows(InvalidRequestException.class, () -> cache.set(P + "k".repeat(1025), "x"));
        assertEquals("key_too_long", raised.getCode());
    }

    @Test
    void t18_token() throws Exception {
        HttpRequest login = HttpRequest.newBuilder(URI.create(URL + "/auth/login"))
                .header("Content-Type", "application/json")
                .POST(HttpRequest.BodyPublishers.ofString(
                        "{\"username\":\"" + USERNAME + "\",\"password\":\"" + PASSWORD + "\"}"))
                .build();
        String reply = HttpClient.newHttpClient().send(login, HttpResponse.BodyHandlers.ofString()).body();
        String token = JsonParser.parseString(reply).getAsJsonObject().get("token").getAsString();

        // The Basic credentials are wrong on purpose: the token is what must be sent.
        TagCache withToken = TagCache.builder().url(URL).basicAuth(USERNAME, "wrong-" + PASSWORD).token(token).build();
        withToken.set(P + "tok", "x");
        assertEquals(Optional.of("x"), withToken.get(P + "tok"));
    }
}
