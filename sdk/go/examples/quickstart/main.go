// Run with a TagCache server on localhost:  go run ./examples/quickstart
//
// TAGCACHE_URL, TAGCACHE_USERNAME and TAGCACHE_PASSWORD override the defaults.
package main

import (
	"context"
	"fmt"
	"log"
	"os"
	"time"

	tagcache "github.com/aminshamim/tagcache/sdk/go"
)

func main() {
	cache, err := tagcache.New(env("TAGCACHE_URL", tagcache.DefaultURL),
		tagcache.WithBasicAuth(env("TAGCACHE_USERNAME", "admin"), env("TAGCACHE_PASSWORD", "password")))
	if err != nil {
		log.Fatal(err)
	}
	if err := run(context.Background(), cache); err != nil {
		log.Fatal(err)
	}
}

func run(ctx context.Context, cache *tagcache.Client) error {
	// Store two users, tagged by what they belong to, for one minute.
	minute := tagcache.WithTTL(time.Minute)
	if err := cache.Set(ctx, "demo:user:1", `{"name":"Ada"}`, tagcache.WithTags("demo:users", "demo:team:blue"), minute); err != nil {
		return err
	}
	if err := cache.Set(ctx, "demo:user:2", `{"name":"Lin"}`, tagcache.WithTags("demo:users", "demo:team:red"), minute); err != nil {
		return err
	}

	value, found, err := cache.Get(ctx, "demo:user:1")
	if err != nil {
		return err
	}
	fmt.Println(value, found) // {"name":"Ada"} true

	keys, err := cache.KeysByTag(ctx, "demo:users", 0)
	if err != nil {
		return err
	}
	fmt.Println(keys) // [demo:user:1 demo:user:2] (order not guaranteed)

	// Team blue changed: drop everything that depended on it, in one call.
	removed, err := cache.InvalidateTag(ctx, "demo:team:blue")
	if err != nil {
		return err
	}
	fmt.Println(removed) // 1

	_, found, err = cache.Get(ctx, "demo:user:1")
	if err != nil {
		return err
	}
	fmt.Println(found) // false

	entry, err := cache.GetEntry(ctx, "demo:user:2")
	if err != nil {
		return err
	}
	fmt.Printf("%s %s %v ttl=%dms\n", entry.Key, entry.Value, entry.Tags, *entry.TTLMs)

	_, err = cache.InvalidateTag(ctx, "demo:users")
	return err
}

func env(name, fallback string) string {
	if value := os.Getenv(name); value != "" {
		return value
	}
	return fallback
}
