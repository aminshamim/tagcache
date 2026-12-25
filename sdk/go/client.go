package tagcache

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"strconv"
	"strings"
	"time"
	"unicode/utf8"
)

// DefaultURL is where a TagCache server listens by default.
const DefaultURL = "http://127.0.0.1:8888"

// Client is a connection to one TagCache server. It is safe for concurrent use.
type Client struct {
	base    string // scheme://host[/prefix], no trailing slash
	basic   string // Authorization header for Basic auth, if any
	token   string
	timeout time.Duration
	http    *http.Client
}

// New returns a Client for the server at baseURL, e.g. "http://127.0.0.1:8888".
// An empty baseURL means DefaultURL; a trailing "/" is ignored.
func New(baseURL string, opts ...Option) (*Client, error) {
	if baseURL == "" {
		baseURL = DefaultURL
	}
	u, err := url.Parse(baseURL)
	if err != nil || (u.Scheme != "http" && u.Scheme != "https") || u.Host == "" {
		return nil, fmt.Errorf("tagcache: url must look like http://host:port, got %q", baseURL)
	}
	c := &Client{
		base:    u.Scheme + "://" + u.Host + strings.TrimRight(u.EscapedPath(), "/"),
		timeout: 5 * time.Second,
		http:    &http.Client{},
	}
	for _, opt := range opts {
		opt(c)
	}
	return c, nil
}

// ---- writing ----

// Set stores value under key, replacing what was there.
func (c *Client) Set(ctx context.Context, key, value string, opts ...SetOption) error {
	body, err := writeBody(key, value, opts)
	if err != nil {
		return err
	}
	return c.do(ctx, http.MethodPost, "/put", body, nil)
}

// Add stores value only if key does not exist. It reports whether it was stored.
func (c *Client) Add(ctx context.Context, key, value string, opts ...SetOption) (bool, error) {
	body, err := writeBody(key, value, opts)
	if err != nil {
		return false, err
	}
	var reply struct {
		Added bool `json:"added"`
	}
	err = c.do(ctx, http.MethodPost, "/add", body, &reply)
	return reply.Added, err
}

// Increment adds by to a counter (created at by if missing) and returns the
// new value. WithTags and WithTTL, when given, replace the key's tags and
// lifetime. A value that is not an integer gives an InvalidRequestError.
func (c *Client) Increment(ctx context.Context, key string, by int64, opts ...SetOption) (int64, error) {
	return c.count(ctx, "/incr", key, by, opts)
}

// Decrement subtracts by from a counter and returns the new value. See Increment.
func (c *Client) Decrement(ctx context.Context, key string, by int64, opts ...SetOption) (int64, error) {
	return c.count(ctx, "/decr", key, by, opts)
}

// ---- reading ----

// Get returns the value stored under key. found is false when there is none.
func (c *Client) Get(ctx context.Context, key string) (value string, found bool, err error) {
	if err := checkKey(key); err != nil {
		return "", false, err
	}
	var reply struct {
		Value *string `json:"value"`
	}
	if err := c.do(ctx, http.MethodGet, "/get/"+url.PathEscape(key), nil, &reply); err != nil || reply.Value == nil {
		return "", false, err
	}
	return *reply.Value, true, nil
}

// GetEntry returns the value with its tags, remaining lifetime and creation
// time. It returns nil, nil when the key does not exist.
func (c *Client) GetEntry(ctx context.Context, key string) (*Entry, error) {
	if err := checkKey(key); err != nil {
		return nil, err
	}
	var reply struct {
		Entry
		Error string `json:"error"`
	}
	if err := c.do(ctx, http.MethodGet, "/keys/"+url.PathEscape(key)+"?raw=true", nil, &reply); err != nil || reply.Error == "not_found" {
		return nil, err
	}
	return &reply.Entry, nil
}

// GetMany returns the values of the keys that exist; missing keys are left out.
func (c *Client) GetMany(ctx context.Context, keys []string) (map[string]string, error) {
	var reply struct {
		Items []Entry `json:"items"`
	}
	if err := c.do(ctx, http.MethodPost, "/keys/bulk/get", map[string]any{"keys": list(keys), "raw": true}, &reply); err != nil {
		return nil, err
	}
	values := make(map[string]string, len(reply.Items))
	for _, item := range reply.Items {
		values[item.Key] = item.Value
	}
	return values, nil
}

// KeysByTag returns the names of the keys carrying tag, at most limit of them
// (0 = no limit).
func (c *Client) KeysByTag(ctx context.Context, tag string, limit int) ([]string, error) {
	query := url.Values{"tag": {tag}}
	if limit > 0 {
		query.Set("limit", strconv.Itoa(limit))
	}
	var reply struct {
		Keys []string `json:"keys"`
	}
	err := c.do(ctx, http.MethodGet, "/keys-by-tag?"+query.Encode(), nil, &reply)
	return reply.Keys, err
}

// Search finds keys by tags, key prefix or glob pattern. The entries come back
// without values.
func (c *Client) Search(ctx context.Context, query Search) ([]Entry, error) {
	body := map[string]any{}
	if len(query.TagAny) > 0 {
		body["tag_any"] = query.TagAny
	}
	if len(query.TagAll) > 0 {
		body["tag_all"] = query.TagAll
	}
	if query.Prefix != "" {
		body["q"] = query.Prefix
	}
	if query.Pattern != "" {
		body["pattern"] = query.Pattern
	}
	if query.Limit > 0 {
		body["limit"] = query.Limit
	}
	var reply struct {
		Keys []Entry `json:"keys"`
	}
	err := c.do(ctx, http.MethodPost, "/search", body, &reply)
	return reply.Keys, err
}

// ---- removing ----

// Delete removes one key. It reports whether the key existed.
func (c *Client) Delete(ctx context.Context, key string) (bool, error) {
	if err := checkKey(key); err != nil {
		return false, err
	}
	var reply struct {
		Success bool `json:"success"`
	}
	err := c.do(ctx, http.MethodPost, "/invalidate-key", map[string]any{"key": key}, &reply)
	return reply.Success, err
}

// DeleteMany removes several keys and returns how many existed.
func (c *Client) DeleteMany(ctx context.Context, keys []string) (int, error) {
	return c.removed(ctx, "/invalidate/keys", map[string]any{"keys": list(keys)})
}

// InvalidateTag removes every key carrying tag and returns how many were removed.
func (c *Client) InvalidateTag(ctx context.Context, tag string) (int, error) {
	return c.removed(ctx, "/invalidate-tag", map[string]any{"tag": tag})
}

// InvalidateTags removes the keys carrying any of tags (ModeAny) or all of
// them (ModeAll) and returns how many were removed. An empty mode means ModeAny.
func (c *Client) InvalidateTags(ctx context.Context, tags []string, mode Mode) (int, error) {
	if mode == "" {
		mode = ModeAny
	}
	return c.removed(ctx, "/invalidate/tags", map[string]any{"tags": list(tags), "mode": mode})
}

// Flush removes everything on the server and returns how many keys were removed.
func (c *Client) Flush(ctx context.Context) (int, error) {
	return c.removed(ctx, "/flush", nil)
}

// ---- server ----

// Stats returns the server's hit/miss counters, item count and memory figures.
func (c *Client) Stats(ctx context.Context) (*Stats, error) {
	stats := new(Stats)
	if err := c.do(ctx, http.MethodGet, "/stats", nil, stats); err != nil {
		return nil, err
	}
	return stats, nil
}

// Health reports whether the server is up. An unreachable server gives false,
// not an error.
func (c *Client) Health(ctx context.Context) bool {
	var reply struct {
		Status string `json:"status"`
	}
	return c.do(ctx, http.MethodGet, "/health", nil, &reply) == nil && reply.Status == "ok"
}

// ---- plumbing ----

func (c *Client) count(ctx context.Context, path, key string, by int64, opts []SetOption) (int64, error) {
	if err := checkKey(key); err != nil {
		return 0, err
	}
	body := map[string]any{"key": key, "by": by}
	applyOptions(body, opts)
	var reply struct {
		Value int64 `json:"value"`
	}
	err := c.do(ctx, http.MethodPost, path, body, &reply)
	return reply.Value, err
}

func (c *Client) removed(ctx context.Context, path string, body map[string]any) (int, error) {
	var reply struct {
		Count int `json:"count"`
	}
	err := c.do(ctx, http.MethodPost, path, body, &reply)
	return reply.Count, err
}

// do sends one request and decodes the JSON object in the reply into out.
// path is already escaped; it is parsed, not re-encoded, so the server sees it as written.
func (c *Client) do(ctx context.Context, method, path string, body map[string]any, out any) error {
	var payload io.Reader
	if body != nil {
		raw, err := json.Marshal(body)
		if err != nil {
			return &ConnectionError{Err: err}
		}
		payload = bytes.NewReader(raw)
	}
	if c.timeout > 0 {
		var cancel context.CancelFunc
		ctx, cancel = context.WithTimeout(ctx, c.timeout)
		defer cancel()
	}
	request, err := http.NewRequestWithContext(ctx, method, c.base+path, payload)
	if err != nil {
		return &ConnectionError{Err: err}
	}
	request.Header.Set("Accept", "application/json")
	request.Header.Set("Content-Type", "application/json")
	if c.token != "" {
		request.Header.Set("Authorization", "Bearer "+c.token)
	} else if c.basic != "" {
		request.Header.Set("Authorization", c.basic)
	}

	response, err := c.http.Do(request)
	if err != nil {
		return &ConnectionError{Err: err}
	}
	defer response.Body.Close()
	raw, err := io.ReadAll(response.Body)
	if err != nil {
		return &ConnectionError{Err: err}
	}

	status := response.StatusCode
	success := status >= 200 && status < 300
	if status == http.StatusUnauthorized {
		return ErrUnauthorized
	}
	text := string(raw)
	if len(raw) == 0 {
		raw = []byte("{}")
	}
	var envelope struct {
		OK    *bool  `json:"ok"`
		Error string `json:"error"`
	}
	if json.Unmarshal(raw, &envelope) != nil {
		if success {
			return &ConnectionError{Err: fmt.Errorf("expected a JSON object from %s, got: %.200s", path, raw)}
		}
		return &ServerError{Status: status, Body: text}
	}
	if status == http.StatusBadRequest || (success && envelope.OK != nil && !*envelope.OK) {
		if envelope.Error == "" {
			envelope.Error = "invalid_request"
		}
		return &InvalidRequestError{Code: envelope.Error}
	}
	if !success {
		return &ServerError{Status: status, Body: text}
	}
	if out != nil {
		if err := json.Unmarshal(raw, out); err != nil {
			return &ConnectionError{Err: fmt.Errorf("unexpected reply from %s: %w", path, err)}
		}
	}
	return nil
}

// checkKey rejects the one key the server cannot: an empty path segment would hit another route.
func checkKey(key string) error {
	if key == "" {
		return &InvalidRequestError{Code: "empty_key"}
	}
	return nil
}

func writeBody(key, value string, opts []SetOption) (map[string]any, error) {
	if err := checkKey(key); err != nil {
		return nil, err
	}
	if !utf8.ValidString(value) {
		// JSON cannot carry it; encoding/json would silently replace the bad bytes.
		return nil, &InvalidRequestError{Code: "invalid_utf8"}
	}
	body := map[string]any{"key": key, "value": value, "tags": []string{}}
	applyOptions(body, opts)
	return body, nil
}

func applyOptions(body map[string]any, opts []SetOption) {
	var o setOptions
	for _, opt := range opts {
		opt(&o)
	}
	if o.tags != nil {
		body["tags"] = o.tags
	}
	if o.ttl != nil {
		body["ttl_ms"] = max(1, int64((*o.ttl+time.Millisecond-1)/time.Millisecond))
	}
}

// list makes a nil slice encode as [] instead of null, which the server rejects.
func list(items []string) []string {
	if items == nil {
		return []string{}
	}
	return items
}
