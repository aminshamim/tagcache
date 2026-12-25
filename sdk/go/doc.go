// Package tagcache is a client for TagCache, an in-memory cache server with
// tag-based invalidation. It talks to the server's HTTP JSON API and uses only
// the standard library.
//
//	cache, err := tagcache.New("http://127.0.0.1:8888", tagcache.WithBasicAuth("admin", "password"))
//	if err != nil {
//		return err
//	}
//	ctx := context.Background()
//
//	err = cache.Set(ctx, "user:42", `{"name":"Ada"}`,
//		tagcache.WithTags("users", "tenant:7"), tagcache.WithTTL(time.Minute))
//
//	value, found, err := cache.Get(ctx, "user:42") // found is false when the key is missing
//
//	removed, err := cache.InvalidateTag(ctx, "tenant:7") // removes every key tagged tenant:7
//
// Values are strings and are never parsed: storing "42" returns "42".
// Serialising objects is the caller's job. A missing key is never an error.
//
// A [Client] is safe for concurrent use and reuses connections; create one and
// share it.
//
// # Errors
//
// Every error returned by a [Client] method is one of four kinds:
//
//	errors.Is(err, tagcache.ErrUnauthorized)   // HTTP 401: wrong credentials
//
//	var invalid *tagcache.InvalidRequestError  // the server refused the request;
//	errors.As(err, &invalid)                   // invalid.Code is e.g. "key_too_long"
//
//	var server *tagcache.ServerError           // any other non-2xx status;
//	errors.As(err, &server)                    // server.Status, server.Body
//
//	var connection *tagcache.ConnectionError   // could not connect, timed out,
//	errors.As(err, &connection)                // or the reply was not JSON
//
// A [ConnectionError] wraps its cause, so errors.Is(err, context.DeadlineExceeded)
// and errors.Is(err, context.Canceled) also work.
package tagcache
