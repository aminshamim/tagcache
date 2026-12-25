package tagcache

import (
	"errors"
	"fmt"
)

// ErrUnauthorized is returned when the server rejects the credentials (HTTP 401).
// Check it with errors.Is.
var ErrUnauthorized = errors.New("tagcache: unauthorized")

// InvalidRequestError is returned when the server refuses a request: HTTP 400,
// or a reply of {"ok": false}. Check it with errors.As.
type InvalidRequestError struct {
	// Code is the server's reason, e.g. "key_too_long", "value_too_large",
	// "too_many_tags", "tag_too_long" or "out_of_memory". The client itself
	// reports "empty_key" and "invalid_utf8".
	Code string
}

func (e *InvalidRequestError) Error() string { return "tagcache: invalid request: " + e.Code }

// ServerError is returned for any other non-2xx status. Check it with errors.As.
type ServerError struct {
	Status int    // HTTP status code
	Body   string // response body, as sent
}

func (e *ServerError) Error() string {
	if e.Body == "" {
		return fmt.Sprintf("tagcache: HTTP %d", e.Status)
	}
	return fmt.Sprintf("tagcache: HTTP %d: %.200s", e.Status, e.Body)
}

// ConnectionError is returned when the server could not be reached, the request
// timed out or was cancelled, or the reply was not the expected JSON. Check it
// with errors.As; Err is the cause and is reachable through errors.Is.
type ConnectionError struct {
	Err error
}

func (e *ConnectionError) Error() string { return "tagcache: " + e.Err.Error() }

func (e *ConnectionError) Unwrap() error { return e.Err }
