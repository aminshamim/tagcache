import io.github.aminshamim.tagcache.SetOptions;
import io.github.aminshamim.tagcache.TagCache;
import java.time.Duration;

/** Run with a TagCache server on localhost: {@code ./gradlew quickstart}. */
public final class Quickstart {
    private Quickstart() {}

    public static void main(String[] args) {
        TagCache cache = TagCache.builder()
                .url(System.getenv().getOrDefault("TAGCACHE_URL", "http://127.0.0.1:8888"))
                .basicAuth("admin", "password")
                .build();

        // Store two users, tagged by what they belong to, for one minute.
        Duration minute = Duration.ofMinutes(1);
        cache.set("demo:user:1", "{\"name\":\"Ada\"}", new SetOptions().tags("demo:users", "demo:team:blue").ttl(minute));
        cache.set("demo:user:2", "{\"name\":\"Lin\"}", new SetOptions().tags("demo:users", "demo:team:red").ttl(minute));

        System.out.println(cache.get("demo:user:1"));       // Optional[{"name":"Ada"}]
        System.out.println(cache.keysByTag("demo:users"));  // [demo:user:1, demo:user:2] (order not guaranteed)

        // Team blue changed: drop everything that depended on it, in one call.
        System.out.println(cache.invalidateTag("demo:team:blue"));  // 1
        System.out.println(cache.get("demo:user:1"));               // Optional.empty
        System.out.println(cache.getEntry("demo:user:2"));          // Optional[Entry{key=demo:user:2, value=..., tags=[...], ...}]

        cache.invalidateTag("demo:users");
    }
}
