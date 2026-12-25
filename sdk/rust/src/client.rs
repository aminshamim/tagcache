//! The TagCache client.

use std::collections::HashMap;
use std::fmt::{self, Write as _};
use std::sync::Arc;
use std::time::Duration;

use reqwest::{header::ACCEPT, Method};
use serde::de::DeserializeOwned;
use serde_json::{json, Map, Value};

use crate::{Entry, Error, Mode, Result, Search, SetOptions, Stats};

type Object = Map<String, Value>;

/// A connection to one TagCache server.
///
/// Cloning is cheap and clones share one connection pool, so create one client
/// and hand out clones to tasks.
#[derive(Clone)]
pub struct TagCache {
    inner: Arc<Inner>,
}

struct Inner {
    http: reqwest::Client,
    base: String,
    auth: Auth,
}

enum Auth {
    None,
    Basic(String, String),
    Bearer(String),
}

/// Configures a [`TagCache`]; start with [`TagCache::builder`].
#[derive(Clone)]
pub struct Builder {
    url: String,
    basic: Option<(String, String)>,
    token: Option<String>,
    timeout: Duration,
}

impl Builder {
    /// Base URL of the server. Default `http://127.0.0.1:8888`; a trailing `/` is ignored.
    pub fn url(mut self, url: impl Into<String>) -> Self {
        self.url = url.into();
        self
    }

    /// Sends HTTP Basic auth on every request.
    pub fn basic_auth(mut self, username: impl Into<String>, password: impl Into<String>) -> Self {
        self.basic = Some((username.into(), password.into()));
        self
    }

    /// Sends `Authorization: Bearer <token>` on every request, instead of Basic auth.
    pub fn token(mut self, token: impl Into<String>) -> Self {
        self.token = Some(token.into());
        self
    }

    /// Time allowed per request, covering connect and read. Default 5 seconds.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Creates the client. Does not contact the server.
    ///
    /// Fails with [`Error::InvalidRequest`] (code `invalid_url`) unless the URL
    /// looks like `http://host:port`.
    pub fn build(self) -> Result<TagCache> {
        let valid = reqwest::Url::parse(&self.url)
            .is_ok_and(|url| matches!(url.scheme(), "http" | "https") && url.has_host());
        if !valid {
            return Err(invalid("invalid_url"));
        }
        let auth = match (self.token, self.basic) {
            (Some(token), _) => Auth::Bearer(token),
            (None, Some((username, password))) => Auth::Basic(username, password),
            (None, None) => Auth::None,
        };
        let http = reqwest::Client::builder()
            .timeout(self.timeout)
            .build()
            .map_err(connection)?;
        let base = self.url.trim_end_matches('/').to_owned();
        Ok(TagCache {
            inner: Arc::new(Inner { http, base, auth }),
        })
    }
}

impl TagCache {
    /// A client for `url` without credentials. See [`TagCache::builder`] for auth and timeout.
    pub fn new(url: impl Into<String>) -> Result<Self> {
        Self::builder().url(url).build()
    }

    /// Starts configuring a client.
    pub fn builder() -> Builder {
        Builder {
            url: "http://127.0.0.1:8888".to_owned(),
            basic: None,
            token: None,
            timeout: Duration::from_secs(5),
        }
    }

    // ---- writing ------------------------------------------------------------------------

    /// Stores `value` under `key` without tags, replacing what was there.
    pub async fn set(&self, key: &str, value: &str) -> Result<()> {
        self.set_with(key, value, SetOptions::default()).await
    }

    /// Stores `value` under `key` with tags and/or a lifetime, replacing what was there.
    pub async fn set_with(&self, key: &str, value: &str, options: SetOptions) -> Result<()> {
        self.store("/put", key, value, options).await.map(drop)
    }

    /// Stores `value` only if `key` does not exist. `true` if it was stored.
    pub async fn add(&self, key: &str, value: &str) -> Result<bool> {
        self.add_with(key, value, SetOptions::default()).await
    }

    /// [`add`](Self::add) with tags and/or a lifetime.
    pub async fn add_with(&self, key: &str, value: &str, options: SetOptions) -> Result<bool> {
        let data = self.store("/add", key, value, options).await?;
        Ok(data.get("added").and_then(Value::as_bool).unwrap_or(false))
    }

    /// Adds `by` to a counter (created at `by` if missing) and returns the new value.
    ///
    /// Fails with [`Error::InvalidRequest`] when the stored value is not an integer.
    pub async fn increment(&self, key: &str, by: i64) -> Result<i64> {
        self.increment_with(key, by, SetOptions::default()).await
    }

    /// [`increment`](Self::increment), also replacing the key's tags and/or lifetime.
    pub async fn increment_with(&self, key: &str, by: i64, options: SetOptions) -> Result<i64> {
        self.count("/incr", key, by, options).await
    }

    /// Subtracts `by` from a counter and returns the new value.
    pub async fn decrement(&self, key: &str, by: i64) -> Result<i64> {
        self.decrement_with(key, by, SetOptions::default()).await
    }

    /// [`decrement`](Self::decrement), also replacing the key's tags and/or lifetime.
    pub async fn decrement_with(&self, key: &str, by: i64, options: SetOptions) -> Result<i64> {
        self.count("/decr", key, by, options).await
    }

    // ---- reading ------------------------------------------------------------------------

    /// The value stored under `key`, or `None`.
    pub async fn get(&self, key: &str) -> Result<Option<String>> {
        let mut data = self
            .call(Method::GET, &format!("/get/{}", segment(key)?), None)
            .await?;
        decode(data.remove("value").unwrap_or_default())
    }

    /// The value with its tags, remaining lifetime and creation time, or `None`.
    pub async fn get_entry(&self, key: &str) -> Result<Option<Entry>> {
        let path = format!("/keys/{}?raw=true", segment(key)?);
        let data = self.call(Method::GET, &path, None).await?;
        if data.get("error").and_then(Value::as_str) == Some("not_found") {
            return Ok(None);
        }
        decode(Value::Object(data)).map(Some)
    }

    /// Values for the keys that exist; missing keys are left out.
    pub async fn get_many(&self, keys: &[impl AsRef<str>]) -> Result<HashMap<String, String>> {
        let mut data = self
            .post("/keys/bulk/get", json!({"keys": strs(keys), "raw": true}))
            .await?;
        let items: Vec<Entry> = list(&mut data, "items")?;
        Ok(items
            .into_iter()
            .filter_map(|item| Some((item.key, item.value?)))
            .collect())
    }

    /// Names of the keys carrying `tag`, at most `limit` of them when given.
    pub async fn keys_by_tag(&self, tag: &str, limit: Option<usize>) -> Result<Vec<String>> {
        let mut path = format!("/keys-by-tag?tag={}", encode(tag));
        if let Some(limit) = limit {
            let _ = write!(path, "&limit={limit}");
        }
        list(&mut self.call(Method::GET, &path, None).await?, "keys")
    }

    /// Finds keys by tags, key prefix or glob pattern. Entries come back without values.
    pub async fn search(&self, query: Search) -> Result<Vec<Entry>> {
        list(&mut self.post("/search", json!(query)).await?, "keys")
    }

    // ---- removing -----------------------------------------------------------------------

    /// Removes one key. `true` if it existed.
    pub async fn delete(&self, key: &str) -> Result<bool> {
        check_key(key)?;
        let data = self.post("/invalidate-key", json!({"key": key})).await?;
        Ok(data
            .get("success")
            .and_then(Value::as_bool)
            .unwrap_or(false))
    }

    /// Removes several keys. Returns how many existed.
    pub async fn delete_many(&self, keys: &[impl AsRef<str>]) -> Result<u64> {
        self.removed("/invalidate/keys", Some(json!({"keys": strs(keys)})))
            .await
    }

    /// Removes every key carrying `tag`. Returns how many were removed.
    pub async fn invalidate_tag(&self, tag: &str) -> Result<u64> {
        self.removed("/invalidate-tag", Some(json!({"tag": tag})))
            .await
    }

    /// Removes keys carrying any of `tags` ([`Mode::Any`]) or all of them ([`Mode::All`]).
    pub async fn invalidate_tags(&self, tags: &[impl AsRef<str>], mode: Mode) -> Result<u64> {
        self.removed(
            "/invalidate/tags",
            Some(json!({"tags": strs(tags), "mode": mode})),
        )
        .await
    }

    /// Removes everything. Returns how many keys were removed.
    pub async fn flush(&self) -> Result<u64> {
        self.removed("/flush", None).await
    }

    // ---- server -------------------------------------------------------------------------

    /// Hit/miss counters, item count and memory figures.
    pub async fn stats(&self) -> Result<Stats> {
        decode(Value::Object(self.call(Method::GET, "/stats", None).await?))
    }

    /// `true` if the server is up. An unreachable server gives `false`, not an error.
    pub async fn health(&self) -> bool {
        self.call(Method::GET, "/health", None)
            .await
            .is_ok_and(|data| data.get("status").and_then(Value::as_str) == Some("ok"))
    }

    // ---- plumbing -----------------------------------------------------------------------

    async fn store(
        &self,
        path: &str,
        key: &str,
        value: &str,
        options: SetOptions,
    ) -> Result<Object> {
        check_key(key)?;
        let mut body =
            json!({"key": key, "value": value, "tags": options.tags.unwrap_or_default()});
        if let Some(ttl) = options.ttl {
            body["ttl_ms"] = ttl_ms(ttl).into();
        }
        self.post(path, body).await
    }

    async fn count(&self, path: &str, key: &str, by: i64, options: SetOptions) -> Result<i64> {
        check_key(key)?;
        let mut body = json!({"key": key, "by": by});
        // Only sent when given: when present they replace the key's tags and lifetime.
        if let Some(tags) = options.tags {
            body["tags"] = tags.into();
        }
        if let Some(ttl) = options.ttl {
            body["ttl_ms"] = ttl_ms(ttl).into();
        }
        let data = self.post(path, body).await?;
        data.get("value").and_then(Value::as_i64).ok_or_else(|| {
            Error::Connection(format!("no integer `value` in the reply from {path}"))
        })
    }

    async fn removed(&self, path: &str, body: Option<Value>) -> Result<u64> {
        let data = self.call(Method::POST, path, body).await?;
        Ok(data.get("count").and_then(Value::as_u64).unwrap_or(0))
    }

    async fn post(&self, path: &str, body: Value) -> Result<Object> {
        self.call(Method::POST, path, Some(body)).await
    }

    /// Sends one request and maps the reply onto the contract's error kinds.
    async fn call(&self, method: Method, path: &str, body: Option<Value>) -> Result<Object> {
        let Inner { http, base, auth } = &*self.inner;
        let mut request = http
            .request(method, format!("{base}{path}"))
            .header(ACCEPT, "application/json");
        request = match auth {
            Auth::None => request,
            Auth::Basic(username, password) => request.basic_auth(username, Some(password)),
            Auth::Bearer(token) => request.bearer_auth(token),
        };
        if let Some(body) = body {
            request = request.json(&body);
        }
        let response = request.send().await.map_err(connection)?;
        let status = response.status();
        let text = response.text().await.map_err(connection)?;

        if status.as_u16() == 401 {
            return Err(Error::Unauthorized);
        }
        let data: Option<Object> = if text.is_empty() {
            Some(Object::new())
        } else {
            serde_json::from_str(&text).ok()
        };
        match data {
            Some(data)
                if status.as_u16() == 400
                    || (status.is_success() && data.get("ok") == Some(&Value::Bool(false))) =>
            {
                Err(invalid(
                    data.get("error")
                        .and_then(Value::as_str)
                        .unwrap_or("invalid_request"),
                ))
            }
            Some(data) if status.is_success() => Ok(data),
            None if status.is_success() => Err(Error::Connection(format!(
                "expected a JSON object from {path}, got: {text:.200}"
            ))),
            _ => Err(Error::Server {
                status: status.as_u16(),
                body: text,
            }),
        }
    }
}

impl fmt::Debug for TagCache {
    // Hand-written so credentials never end up in logs.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TagCache")
            .field("url", &self.inner.base)
            .finish_non_exhaustive()
    }
}

fn invalid(code: &str) -> Error {
    Error::InvalidRequest {
        code: code.to_owned(),
    }
}

/// A reqwest error with its causes, which carry the useful part ("connection refused").
fn connection(error: reqwest::Error) -> Error {
    let mut message = error.to_string();
    let mut source = std::error::Error::source(&error);
    while let Some(cause) = source {
        let _ = write!(message, ": {cause}");
        source = cause.source();
    }
    Error::Connection(message)
}

fn decode<T: DeserializeOwned>(value: Value) -> Result<T> {
    serde_json::from_value(value)
        .map_err(|error| Error::Connection(format!("unexpected reply: {error}")))
}

/// The array at `data[field]`, decoded; missing or null is an empty list.
fn list<T: DeserializeOwned>(data: &mut Object, field: &str) -> Result<Vec<T>> {
    Ok(decode::<Option<Vec<T>>>(data.remove(field).unwrap_or_default())?.unwrap_or_default())
}

fn strs(items: &[impl AsRef<str>]) -> Vec<&str> {
    items.iter().map(AsRef::as_ref).collect()
}

/// An empty key cannot be checked by the server: an empty path segment hits a different route.
fn check_key(key: &str) -> Result<()> {
    if key.is_empty() {
        return Err(invalid("empty_key"));
    }
    Ok(())
}

/// `key` percent-encoded as a single URL path segment.
fn segment(key: &str) -> Result<String> {
    check_key(key)?;
    Ok(encode(key))
}

/// Percent-encodes everything but RFC 3986 unreserved characters.
fn encode(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

/// Whole milliseconds, rounded up to at least 1.
fn ttl_ms(ttl: Duration) -> u64 {
    u64::try_from(ttl.as_nanos().div_ceil(1_000_000))
        .unwrap_or(u64::MAX)
        .max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_one_path_segment() {
        assert_eq!(
            encode("a/b c?d#e=ü%41-._~"),
            "a%2Fb%20c%3Fd%23e%3D%C3%BC%2541-._~"
        );
    }

    #[test]
    fn ttl_rounds_up_to_at_least_one_millisecond() {
        assert_eq!(ttl_ms(Duration::ZERO), 1);
        assert_eq!(ttl_ms(Duration::from_nanos(1)), 1);
        assert_eq!(ttl_ms(Duration::from_micros(1500)), 2);
        assert_eq!(ttl_ms(Duration::from_secs(60)), 60_000);
    }
}
