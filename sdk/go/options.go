package tagcache

import (
	"encoding/base64"
	"net/http"
	"time"
)

// Option configures a Client in New.
type Option func(*Client)

// WithBasicAuth sends the username and password as HTTP Basic auth on every request.
func WithBasicAuth(username, password string) Option {
	return func(c *Client) {
		c.basic = "Basic " + base64.StdEncoding.EncodeToString([]byte(username+":"+password))
	}
}

// WithToken sends a bearer token on every request. It takes precedence over WithBasicAuth.
func WithToken(token string) Option {
	return func(c *Client) { c.token = token }
}

// WithTimeout sets the time allowed per request, covering connect and read.
// The default is 5 seconds; zero or less means no limit beyond the context's.
func WithTimeout(d time.Duration) Option {
	return func(c *Client) { c.timeout = d }
}

// WithHTTPClient makes the Client send its requests through hc, for a custom
// transport, proxy or TLS setup. The per-request timeout still applies.
func WithHTTPClient(hc *http.Client) Option {
	return func(c *Client) {
		if hc != nil {
			c.http = hc
		}
	}
}

// SetOption configures Set, Add, Increment and Decrement.
type SetOption func(*setOptions)

type setOptions struct {
	tags []string // nil = not given
	ttl  *time.Duration
}

// WithTags attaches tags to the key, replacing any it had.
func WithTags(tags ...string) SetOption {
	return func(o *setOptions) { o.tags = append([]string{}, tags...) }
}

// WithTTL sets how long the key lives. It is sent as whole milliseconds,
// rounded up to at least 1. Without it the server default applies (normally:
// never expires).
func WithTTL(d time.Duration) SetOption {
	return func(o *setOptions) { o.ttl = &d }
}
