package tagcache_test

import (
	"context"
	"errors"
	"fmt"
	"log"
	"time"

	tagcache "github.com/aminshamim/tagcache/sdk/go"
)

// Store a value with tags, read it back, then remove everything carrying a tag.
func Example() {
	cache, err := tagcache.New("http://127.0.0.1:8888", tagcache.WithBasicAuth("admin", "password"))
	if err != nil {
		log.Fatal(err)
	}
	ctx := context.Background()

	err = cache.Set(ctx, "demo:user:42", `{"name":"Ada"}`,
		tagcache.WithTags("demo:users", "demo:tenant:7"), tagcache.WithTTL(time.Minute))
	if err != nil {
		log.Fatal(err)
	}

	value, found, err := cache.Get(ctx, "demo:user:42")
	if err != nil {
		log.Fatal(err)
	}
	fmt.Println(value, found) // {"name":"Ada"} true

	removed, err := cache.InvalidateTag(ctx, "demo:tenant:7")
	if err != nil {
		log.Fatal(err)
	}
	fmt.Println(removed) // 1
}

// Tell the four kinds of error apart.
func Example_errors() {
	cache, err := tagcache.New("http://127.0.0.1:8888", tagcache.WithBasicAuth("admin", "password"))
	if err != nil {
		log.Fatal(err)
	}

	err = cache.Set(context.Background(), "demo:report", "a very large value")

	var invalid *tagcache.InvalidRequestError
	var server *tagcache.ServerError
	var connection *tagcache.ConnectionError
	switch {
	case err == nil:
		fmt.Println("stored")
	case errors.Is(err, tagcache.ErrUnauthorized):
		fmt.Println("wrong credentials")
	case errors.As(err, &invalid):
		fmt.Println("refused:", invalid.Code) // e.g. value_too_large
	case errors.As(err, &server):
		fmt.Println("server error:", server.Status)
	case errors.As(err, &connection):
		fmt.Println("cannot reach the server:", connection.Err)
	}
}
