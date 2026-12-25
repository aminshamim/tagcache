// Conformance tests (the checklist in sdk/README.md) followed by wire-format
// tests. The conformance tests need a running server; see README.md.
package tagcache_test

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"net/http/httptest"
	"os"
	"reflect"
	"sort"
	"strings"
	"sync"
	"testing"
	"time"

	tagcache "github.com/aminshamim/tagcache/sdk/go"
)

const unreachable = "http://127.0.0.1:1"

var (
	serverURL = env("TAGCACHE_URL", "http://127.0.0.1:8888")
	username  = env("TAGCACHE_USERNAME", "admin")
	password  = env("TAGCACHE_PASSWORD", "password")
	ctx       = context.Background()
)

func env(name, fallback string) string {
	if value := os.Getenv(name); value != "" {
		return value
	}
	return fallback
}

// ---- helpers ----

func check(t *testing.T, err error) {
	t.Helper()
	if err != nil {
		t.Fatal(err)
	}
}

func equal(t *testing.T, got, want any) {
	t.Helper()
	if !reflect.DeepEqual(got, want) {
		t.Fatalf("got %#v, want %#v", got, want)
	}
}

// want checks the result of a call: want(t, 2)(cache.DeleteMany(ctx, keys)).
func want[V any](t *testing.T, expected V) func(V, error) {
	t.Helper()
	return func(got V, err error) {
		t.Helper()
		check(t, err)
		equal(t, got, expected)
	}
}

func connect(t *testing.T, url string, opts ...tagcache.Option) *tagcache.Client {
	t.Helper()
	cache, err := tagcache.New(url, opts...)
	check(t, err)
	return cache
}

// scoped returns a client and a key/tag prefix of the test's own, under
// sdktest:go:. Everything under the prefix is removed before and after the test.
func scoped(t *testing.T) (*tagcache.Client, string) {
	t.Helper()
	cache := connect(t, serverURL, tagcache.WithBasicAuth(username, password))
	prefix := "sdktest:go:" + t.Name() + ":"
	purge := func() {
		found, err := cache.Search(ctx, tagcache.Search{Prefix: prefix, Limit: 10_000})
		check(t, err)
		_, err = cache.DeleteMany(ctx, keysOf(found))
		check(t, err)
	}
	purge()
	t.Cleanup(purge)
	return cache, prefix
}

func keysOf(entries []tagcache.Entry) []string {
	keys := make([]string, len(entries))
	for i, entry := range entries {
		keys[i] = entry.Key
	}
	sort.Strings(keys)
	return keys
}

func sorted(items []string) []string {
	items = append([]string{}, items...)
	sort.Strings(items)
	return items
}

func wantValue(t *testing.T, cache *tagcache.Client, key, expected string) {
	t.Helper()
	value, found, err := cache.Get(ctx, key)
	check(t, err)
	if !found || value != expected {
		t.Fatalf("Get(%q) = %q, %v; want %q, true", key, value, found, expected)
	}
}

func wantMissing(t *testing.T, cache *tagcache.Client, key string) {
	t.Helper()
	value, found, err := cache.Get(ctx, key)
	check(t, err)
	if found || value != "" {
		t.Fatalf("Get(%q) = %q, %v; want it missing", key, value, found)
	}
}

// present returns which of the keys exist, sorted.
func present(t *testing.T, cache *tagcache.Client, keys ...string) []string {
	t.Helper()
	values, err := cache.GetMany(ctx, keys)
	check(t, err)
	found := []string{}
	for key := range values {
		found = append(found, key)
	}
	return sorted(found)
}

func wantInvalid(t *testing.T, err error, code string) {
	t.Helper()
	var invalid *tagcache.InvalidRequestError
	if !errors.As(err, &invalid) {
		t.Fatalf("got %v, want an InvalidRequestError", err)
	}
	if code != "" {
		equal(t, invalid.Code, code)
	}
}

// ---- conformance checklist ----

func Test01ValuesAreReturnedUnchanged(t *testing.T) {
	cache, p := scoped(t)
	for _, value := range []string{"hello", "42", `{"a":1}`, "", "línea\n2", "<a&b>"} {
		check(t, cache.Set(ctx, p+"v", value))
		wantValue(t, cache, p+"v", value)
	}
}

func Test02MissingKey(t *testing.T) {
	cache, p := scoped(t)
	wantMissing(t, cache, p+"missing")
	want(t, false)(cache.Delete(ctx, p+"missing"))
}

func Test03AwkwardKey(t *testing.T) {
	cache, p := scoped(t)
	key := p + "a/b c?d#e=ü%41"
	check(t, cache.Set(ctx, key, "x", tagcache.WithTags(p+"awkward")))
	wantValue(t, cache, key, "x")
	entry, err := cache.GetEntry(ctx, key)
	check(t, err)
	equal(t, entry.Key, key)
	want(t, true)(cache.Delete(ctx, key))
	wantMissing(t, cache, key)
}

func Test04Add(t *testing.T) {
	cache, p := scoped(t)
	want(t, true)(cache.Add(ctx, p+"once", "first"))
	want(t, false)(cache.Add(ctx, p+"once", "second"))
	wantValue(t, cache, p+"once", "first")
}

func Test05Counters(t *testing.T) {
	cache, p := scoped(t)
	want(t, int64(1))(cache.Increment(ctx, p+"n", 1))
	want(t, int64(11))(cache.Increment(ctx, p+"n", 10))
	want(t, int64(7))(cache.Decrement(ctx, p+"n", 4))
	wantValue(t, cache, p+"n", "7")

	check(t, cache.Set(ctx, p+"word", "abc"))
	_, err := cache.Increment(ctx, p+"word", 1)
	wantInvalid(t, err, "")

	// Options replace the key's tags and lifetime.
	want(t, int64(8))(cache.Increment(ctx, p+"n", 1, tagcache.WithTags(p+"counted"), tagcache.WithTTL(time.Minute)))
	entry, err := cache.GetEntry(ctx, p+"n")
	check(t, err)
	equal(t, entry.Tags, []string{p + "counted"})
	if entry.TTLMs == nil {
		t.Fatal("Increment with WithTTL left the key without a lifetime")
	}
}

func Test06TTL(t *testing.T) {
	cache, p := scoped(t)
	check(t, cache.Set(ctx, p+"ttl", "x", tagcache.WithTTL(time.Minute)))
	entry, err := cache.GetEntry(ctx, p+"ttl")
	check(t, err)
	if entry.TTLMs == nil || *entry.TTLMs <= 0 || *entry.TTLMs > 60_000 {
		t.Fatalf("TTLMs = %v, want within (0, 60000]", entry.TTLMs)
	}

	check(t, cache.Set(ctx, p+"forever", "x"))
	entry, err = cache.GetEntry(ctx, p+"forever")
	check(t, err)
	if entry.TTLMs != nil {
		t.Fatalf("TTLMs = %d, want nil for a key without a lifetime", *entry.TTLMs)
	}

	check(t, cache.Set(ctx, p+"brief", "x", tagcache.WithTTL(50*time.Millisecond)))
	time.Sleep(200 * time.Millisecond)
	wantMissing(t, cache, p+"brief")
}

func Test07GetEntry(t *testing.T) {
	cache, p := scoped(t)
	check(t, cache.Set(ctx, p+"e", "42", tagcache.WithTags(p+"t1", p+"t2")))
	entry, err := cache.GetEntry(ctx, p+"e")
	check(t, err)
	equal(t, entry.Key, p+"e")
	equal(t, entry.Value, "42")
	equal(t, sorted(entry.Tags), []string{p + "t1", p + "t2"})
	if entry.CreatedMs <= 0 {
		t.Fatalf("CreatedMs = %d, want a Unix time", entry.CreatedMs)
	}

	missing, err := cache.GetEntry(ctx, p+"missing")
	check(t, err)
	if missing != nil {
		t.Fatalf("got %+v for a missing key, want nil", missing)
	}
}

func Test08GetMany(t *testing.T) {
	cache, p := scoped(t)
	check(t, cache.Set(ctx, p+"m1", "1"))
	check(t, cache.Set(ctx, p+"m2", `{"b":2}`))
	want(t, map[string]string{p + "m1": "1", p + "m2": `{"b":2}`})(
		cache.GetMany(ctx, []string{p + "m1", p + "m2", p + "missing"}))
	want(t, map[string]string{})(cache.GetMany(ctx, nil))
}

func Test09DeleteMany(t *testing.T) {
	cache, p := scoped(t)
	check(t, cache.Set(ctx, p+"d1", "x"))
	check(t, cache.Set(ctx, p+"d2", "x"))
	want(t, 2)(cache.DeleteMany(ctx, []string{p + "d1", p + "d2", p + "missing"}))
	want(t, 0)(cache.DeleteMany(ctx, nil))
}

func Test10InvalidateTag(t *testing.T) {
	cache, p := scoped(t)
	check(t, cache.Set(ctx, p+"a", "x", tagcache.WithTags(p+"red")))
	check(t, cache.Set(ctx, p+"b", "x", tagcache.WithTags(p+"red", p+"blue")))
	check(t, cache.Set(ctx, p+"c", "x", tagcache.WithTags(p+"blue")))
	want(t, 2)(cache.InvalidateTag(ctx, p+"red"))
	equal(t, present(t, cache, p+"a", p+"b", p+"c"), []string{p + "c"})
}

func Test11InvalidateTags(t *testing.T) {
	cache, p := scoped(t)
	fill := func() {
		check(t, cache.Set(ctx, p+"a", "x", tagcache.WithTags(p+"red")))
		check(t, cache.Set(ctx, p+"b", "x", tagcache.WithTags(p+"red", p+"blue")))
		check(t, cache.Set(ctx, p+"c", "x", tagcache.WithTags(p+"green")))
	}
	tags := []string{p + "red", p + "blue"}

	fill()
	want(t, 1)(cache.InvalidateTags(ctx, tags, tagcache.ModeAll))
	equal(t, present(t, cache, p+"a", p+"b", p+"c"), []string{p + "a", p + "c"})

	fill()
	want(t, 2)(cache.InvalidateTags(ctx, tags, tagcache.ModeAny))
	equal(t, present(t, cache, p+"a", p+"b", p+"c"), []string{p + "c"})

	_, err := cache.InvalidateTags(ctx, tags, "some")
	wantInvalid(t, err, "unknown_mode")
}

func Test12KeysByTag(t *testing.T) {
	cache, p := scoped(t)
	for _, name := range []string{"a", "b", "c"} {
		check(t, cache.Set(ctx, p+name, "x", tagcache.WithTags(p+"group")))
	}
	keys, err := cache.KeysByTag(ctx, p+"group", 0)
	check(t, err)
	equal(t, sorted(keys), []string{p + "a", p + "b", p + "c"})

	keys, err = cache.KeysByTag(ctx, p+"group", 2)
	check(t, err)
	equal(t, len(keys), 2)
}

func Test13Search(t *testing.T) {
	cache, p := scoped(t)
	check(t, cache.Set(ctx, p+"s:1", "x", tagcache.WithTags(p+"red")))
	check(t, cache.Set(ctx, p+"s:2", "x", tagcache.WithTags(p+"red", p+"blue")))
	check(t, cache.Set(ctx, p+"other", "x", tagcache.WithTags(p+"blue")))
	both := []string{p + "red", p + "blue"}
	search := func(query tagcache.Search) []string {
		t.Helper()
		found, err := cache.Search(ctx, query)
		check(t, err)
		return keysOf(found)
	}
	equal(t, search(tagcache.Search{TagAny: both}), []string{p + "other", p + "s:1", p + "s:2"})
	equal(t, search(tagcache.Search{TagAll: both}), []string{p + "s:2"})
	equal(t, search(tagcache.Search{Prefix: p + "s:"}), []string{p + "s:1", p + "s:2"})
	equal(t, search(tagcache.Search{Pattern: p + "s:?"}), []string{p + "s:1", p + "s:2"})
	equal(t, len(search(tagcache.Search{Prefix: p, Limit: 2})), 2)

	found, err := cache.Search(ctx, tagcache.Search{TagAll: both})
	check(t, err)
	equal(t, found[0].Value, "")
	equal(t, sorted(found[0].Tags), []string{p + "blue", p + "red"})
}

func Test14Stats(t *testing.T) {
	cache, p := scoped(t)
	check(t, cache.Set(ctx, p+"counted", "x"))
	stats, err := cache.Stats(ctx)
	check(t, err)
	if stats.Items < 1 || stats.Puts < 1 || stats.HitRatio < 0 || stats.HitRatio > 1 {
		t.Fatalf("implausible stats: %+v", stats)
	}
}

func Test15Health(t *testing.T) {
	cache, _ := scoped(t)
	equal(t, cache.Health(ctx), true)
	equal(t, connect(t, serverURL).Health(ctx), true) // no credentials needed
	equal(t, connect(t, unreachable, tagcache.WithTimeout(time.Second)).Health(ctx), false)
}

func Test16Errors(t *testing.T) {
	cache, p := scoped(t)

	_, _, err := connect(t, serverURL, tagcache.WithBasicAuth(username, "wrong-"+password)).Get(ctx, p+"x")
	if !errors.Is(err, tagcache.ErrUnauthorized) {
		t.Fatalf("got %v, want ErrUnauthorized", err)
	}

	_, _, err = connect(t, unreachable, tagcache.WithTimeout(time.Second)).Get(ctx, p+"x")
	var connection *tagcache.ConnectionError
	if !errors.As(err, &connection) || connection.Unwrap() == nil {
		t.Fatalf("got %v, want a ConnectionError with a cause", err)
	}

	_, _, err = cache.Get(ctx, "")
	wantInvalid(t, err, "empty_key")
	_, err = cache.GetEntry(ctx, "")
	wantInvalid(t, err, "empty_key")
	wantInvalid(t, cache.Set(ctx, "", "x"), "empty_key")
	_, err = cache.Delete(ctx, "")
	wantInvalid(t, err, "empty_key")
	_, err = cache.Increment(ctx, "", 1)
	wantInvalid(t, err, "empty_key")
	wantInvalid(t, cache.Set(ctx, p+"bytes", "\xff"), "invalid_utf8")
}

func Test17KeyTooLong(t *testing.T) {
	cache, p := scoped(t)
	wantInvalid(t, cache.Set(ctx, p+strings.Repeat("k", 1025), "x"), "key_too_long")
}

func Test18Token(t *testing.T) {
	_, p := scoped(t)
	login := fmt.Sprintf(`{"username":%q,"password":%q}`, username, password)
	response, err := http.Post(serverURL+"/auth/login", "application/json", strings.NewReader(login))
	check(t, err)
	defer response.Body.Close()
	var reply struct {
		Token string `json:"token"`
	}
	check(t, json.NewDecoder(response.Body).Decode(&reply))

	// The token wins over Basic auth, so wrong Basic credentials do not matter.
	cache := connect(t, serverURL, tagcache.WithToken(reply.Token), tagcache.WithBasicAuth(username, "wrong-"+password))
	check(t, cache.Set(ctx, p+"tok", "x"))
	wantValue(t, cache, p+"tok", "x")
}

func Test19ConcurrentUse(t *testing.T) {
	cache, p := scoped(t)
	var group sync.WaitGroup
	failures := make(chan error, 16)
	for worker := 0; worker < 16; worker++ {
		group.Add(1)
		go func(key string) {
			defer group.Done()
			for i := 0; i < 20; i++ {
				if err := cache.Set(ctx, key, key); err != nil {
					failures <- err
					return
				}
				if value, found, err := cache.Get(ctx, key); err != nil || !found || value != key {
					failures <- fmt.Errorf("Get(%q) = %q, %v, %v", key, value, found, err)
					return
				}
			}
		}(fmt.Sprintf("%sw%d", p, worker))
	}
	group.Wait()
	close(failures)
	for err := range failures {
		t.Error(err)
	}
}

// ---- wire format (no TagCache server needed) ----

type request struct{ method, uri, auth, body string }

// fake returns a client for a server that answers every request with status
// and reply, and the last request that server saw.
func fake(t *testing.T, status int, reply string, opts ...tagcache.Option) (*tagcache.Client, *request) {
	t.Helper()
	seen := &request{}
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		body, _ := io.ReadAll(r.Body)
		*seen = request{r.Method, r.RequestURI, r.Header.Get("Authorization"), string(body)}
		w.WriteHeader(status)
		io.WriteString(w, reply)
	}))
	t.Cleanup(server.Close)
	return connect(t, server.URL+"/", opts...), seen // the trailing "/" must be ignored
}

func TestRequests(t *testing.T) {
	cache, seen := fake(t, 200, `{}`)
	tags, ttl := tagcache.WithTags, tagcache.WithTTL
	cases := []struct {
		name   string
		call   func() error
		method string
		uri    string
		body   string
	}{
		{"set", func() error { return cache.Set(ctx, "k", "v") },
			"POST", "/put", `{"key":"k","tags":[],"value":"v"}`},
		{"set with options", func() error { return cache.Set(ctx, "k", "v", tags("a", "b"), ttl(time.Minute)) },
			"POST", "/put", `{"key":"k","tags":["a","b"],"ttl_ms":60000,"value":"v"}`},
		{"ttl rounds up", func() error { return cache.Set(ctx, "k", "v", ttl(1500*time.Microsecond)) },
			"POST", "/put", `{"key":"k","tags":[],"ttl_ms":2,"value":"v"}`},
		{"ttl is at least 1 ms", func() error { return cache.Set(ctx, "k", "v", ttl(0)) },
			"POST", "/put", `{"key":"k","tags":[],"ttl_ms":1,"value":"v"}`},
		{"add", func() error { _, err := cache.Add(ctx, "k", "v", tags("a")); return err },
			"POST", "/add", `{"key":"k","tags":["a"],"value":"v"}`},
		{"increment", func() error { _, err := cache.Increment(ctx, "k", 1); return err },
			"POST", "/incr", `{"by":1,"key":"k"}`},
		{"decrement with options", func() error { _, err := cache.Decrement(ctx, "k", 2, tags(), ttl(time.Second)); return err },
			"POST", "/decr", `{"by":2,"key":"k","tags":[],"ttl_ms":1000}`},
		{"get", func() error { _, _, err := cache.Get(ctx, "a/b c?d#e=ü%41"); return err },
			"GET", "/get/a%2Fb%20c%3Fd%23e=%C3%BC%2541", ""},
		{"get dots", func() error { _, _, err := cache.Get(ctx, ".."); return err },
			"GET", "/get/..", ""},
		{"get entry", func() error { _, err := cache.GetEntry(ctx, "a/b c?d#e=ü%41"); return err },
			"GET", "/keys/a%2Fb%20c%3Fd%23e=%C3%BC%2541?raw=true", ""},
		{"get many", func() error { _, err := cache.GetMany(ctx, []string{"a", "b"}); return err },
			"POST", "/keys/bulk/get", `{"keys":["a","b"],"raw":true}`},
		{"get many nil", func() error { _, err := cache.GetMany(ctx, nil); return err },
			"POST", "/keys/bulk/get", `{"keys":[],"raw":true}`},
		{"delete", func() error { _, err := cache.Delete(ctx, "a/b"); return err },
			"POST", "/invalidate-key", `{"key":"a/b"}`},
		{"delete many", func() error { _, err := cache.DeleteMany(ctx, nil); return err },
			"POST", "/invalidate/keys", `{"keys":[]}`},
		{"invalidate tag", func() error { _, err := cache.InvalidateTag(ctx, "t"); return err },
			"POST", "/invalidate-tag", `{"tag":"t"}`},
		{"invalidate tags", func() error { _, err := cache.InvalidateTags(ctx, []string{"a"}, tagcache.ModeAll); return err },
			"POST", "/invalidate/tags", `{"mode":"all","tags":["a"]}`},
		{"invalidate tags default mode", func() error { _, err := cache.InvalidateTags(ctx, nil, ""); return err },
			"POST", "/invalidate/tags", `{"mode":"any","tags":[]}`},
		{"keys by tag", func() error { _, err := cache.KeysByTag(ctx, "a b&c", 0); return err },
			"GET", "/keys-by-tag?tag=a+b%26c", ""},
		{"keys by tag with limit", func() error { _, err := cache.KeysByTag(ctx, "t", 3); return err },
			"GET", "/keys-by-tag?limit=3&tag=t", ""},
		{"search", func() error {
			_, err := cache.Search(ctx, tagcache.Search{TagAny: []string{"a"}, TagAll: []string{"b"}, Prefix: "pre", Pattern: "p*", Limit: 5})
			return err
		}, "POST", "/search", `{"limit":5,"pattern":"p*","q":"pre","tag_all":["b"],"tag_any":["a"]}`},
		{"search everything", func() error { _, err := cache.Search(ctx, tagcache.Search{}); return err },
			"POST", "/search", `{}`},
		{"flush", func() error { _, err := cache.Flush(ctx); return err },
			"POST", "/flush", ""},
		{"stats", func() error { _, err := cache.Stats(ctx); return err },
			"GET", "/stats", ""},
		{"health", func() error { cache.Health(ctx); return nil },
			"GET", "/health", ""},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			check(t, c.call())
			equal(t, *seen, request{c.method, c.uri, "", c.body})
		})
	}
}

func TestReplies(t *testing.T) {
	cache, _ := fake(t, 200, `{"count":3,"hits":7,"hit_ratio":0.5,"eviction_policy":"lru","shard_count":16}`)
	want(t, 3)(cache.Flush(ctx))
	want(t, &tagcache.Stats{Hits: 7, HitRatio: 0.5, EvictionPolicy: "lru"})(cache.Stats(ctx))

	cache, _ = fake(t, 200, `{"status":"starting"}`)
	equal(t, cache.Health(ctx), false)

	cache, _ = fake(t, 200, "")
	want(t, 0)(cache.Flush(ctx))
}

func TestAuthorizationHeader(t *testing.T) {
	cache, seen := fake(t, 200, `{}`, tagcache.WithBasicAuth("admin", "pw"))
	check(t, cache.Set(ctx, "k", "v"))
	equal(t, seen.auth, "Basic YWRtaW46cHc=")

	cache, seen = fake(t, 200, `{}`, tagcache.WithBasicAuth("admin", "pw"), tagcache.WithToken("secret"))
	check(t, cache.Set(ctx, "k", "v"))
	equal(t, seen.auth, "Bearer secret")
}

func TestErrorKinds(t *testing.T) {
	cases := []struct {
		status int
		reply  string
		want   error
	}{
		{401, `{"error":"unauthorized"}`, tagcache.ErrUnauthorized},
		{400, `{"ok":false,"error":"key_too_long"}`, &tagcache.InvalidRequestError{Code: "key_too_long"}},
		{400, `{}`, &tagcache.InvalidRequestError{Code: "invalid_request"}},
		{200, `{"ok":false,"error":"value is not an integer"}`, &tagcache.InvalidRequestError{Code: "value is not an integer"}},
		{400, `not json`, &tagcache.ServerError{Status: 400, Body: "not json"}},
		{422, `tags: invalid type`, &tagcache.ServerError{Status: 422, Body: "tags: invalid type"}},
		{500, `{"error":"boom"}`, &tagcache.ServerError{Status: 500, Body: `{"error":"boom"}`}},
		{503, ``, &tagcache.ServerError{Status: 503, Body: ""}},
	}
	for _, c := range cases {
		cache, _ := fake(t, c.status, c.reply)
		equal(t, cache.Set(ctx, "k", "v"), c.want)
	}

	// A 2xx reply that is not a JSON object (a proxy's HTML page, say) is a connection problem.
	for _, reply := range []string{"<!doctype html>", `["a"]`, `"text"`} {
		cache, _ := fake(t, 200, reply)
		var connection *tagcache.ConnectionError
		if _, _, err := cache.Get(ctx, "k"); !errors.As(err, &connection) {
			t.Fatalf("reply %q: got %v, want a ConnectionError", reply, err)
		}
	}
}

func TestTimeoutAndCancellation(t *testing.T) {
	release := make(chan struct{})
	server := httptest.NewServer(http.HandlerFunc(func(http.ResponseWriter, *http.Request) { <-release }))
	defer server.Close()
	defer close(release)

	slow := connect(t, server.URL, tagcache.WithTimeout(50*time.Millisecond))
	_, _, err := slow.Get(ctx, "k")
	var connection *tagcache.ConnectionError
	if !errors.As(err, &connection) || !errors.Is(err, context.DeadlineExceeded) {
		t.Fatalf("got %v, want a ConnectionError wrapping context.DeadlineExceeded", err)
	}
	equal(t, slow.Health(ctx), false)

	cancelled, cancel := context.WithCancel(ctx)
	cancel()
	_, _, err = connect(t, server.URL).Get(cancelled, "k")
	if !errors.As(err, &connection) || !errors.Is(err, context.Canceled) {
		t.Fatalf("got %v, want a ConnectionError wrapping context.Canceled", err)
	}
}

func TestNew(t *testing.T) {
	for _, bad := range []string{"127.0.0.1:8888", "ftp://host", "http://", "http://a b"} {
		if _, err := tagcache.New(bad); err == nil {
			t.Errorf("New(%q) succeeded, want an error", bad)
		}
	}
	if _, err := tagcache.New(""); err != nil {
		t.Errorf("New(\"\") should fall back to DefaultURL, got %v", err)
	}

	// A base URL with a path prefix (a reverse proxy mount) is kept; WithHTTPClient is used.
	var uri string
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		uri = r.RequestURI
		io.WriteString(w, `{}`)
	}))
	defer server.Close()
	used := false
	client := &http.Client{Transport: roundTripper(func(r *http.Request) (*http.Response, error) {
		used = true
		return http.DefaultTransport.RoundTrip(r)
	})}
	_, _, err := connect(t, server.URL+"/cache/", tagcache.WithHTTPClient(client)).Get(ctx, "a/b")
	check(t, err)
	equal(t, uri, "/cache/get/a%2Fb")
	equal(t, used, true)
}

type roundTripper func(*http.Request) (*http.Response, error)

func (f roundTripper) RoundTrip(r *http.Request) (*http.Response, error) { return f(r) }
