//! Plain data passed to and returned by the client.

use std::time::Duration;

use serde::{Deserialize, Deserializer, Serialize};

/// A stored key with its metadata.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct Entry {
    /// The key name.
    pub key: String,
    /// The stored value; `None` in [`search`](crate::TagCache::search) results.
    pub value: Option<String>,
    /// The key's tags.
    #[serde(deserialize_with = "null_as_default")]
    pub tags: Vec<String>,
    /// Milliseconds until the key expires; `None` means it never does.
    pub ttl_ms: Option<u64>,
    /// When the key was written, as Unix time in milliseconds.
    pub created_ms: Option<u64>,
}

/// Server counters. Fields an older server does not report stay at zero / empty.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
#[non_exhaustive]
#[allow(missing_docs)] // the names are the documentation
pub struct Stats {
    pub hits: u64,
    pub misses: u64,
    pub puts: u64,
    pub invalidations: u64,
    pub items: u64,
    pub bytes: u64,
    pub tags: u64,
    pub evictions: u64,
    pub used_memory: u64,
    /// `0` means unlimited.
    pub max_memory: u64,
    pub hit_ratio: f64,
    pub eviction_policy: String,
}

/// Optional tags and lifetime for [`set_with`](crate::TagCache::set_with),
/// [`add_with`](crate::TagCache::add_with), [`increment_with`](crate::TagCache::increment_with)
/// and [`decrement_with`](crate::TagCache::decrement_with).
///
/// ```
/// use std::time::Duration;
/// use tagcache_client::SetOptions;
///
/// let options = SetOptions::new().tags(["users", "tenant:7"]).ttl(Duration::from_secs(60));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SetOptions {
    /// Tags for the key. `None` means no tags when storing a value, and
    /// "keep the current tags" when incrementing or decrementing.
    pub tags: Option<Vec<String>>,
    /// How long the key lives. `None` uses the server default (normally: forever).
    pub ttl: Option<Duration>,
}

impl SetOptions {
    /// No tags, server-default lifetime.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the tags.
    pub fn tags(mut self, tags: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.tags = Some(tags.into_iter().map(Into::into).collect());
        self
    }

    /// Sets the lifetime. Sent as whole milliseconds, rounded up to at least 1.
    pub fn ttl(mut self, ttl: Duration) -> Self {
        self.ttl = Some(ttl);
        self
    }
}

/// Which keys [`invalidate_tags`](crate::TagCache::invalidate_tags) removes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Keys carrying at least one of the tags.
    #[default]
    Any,
    /// Keys carrying every one of the tags.
    All,
}

/// A query for [`search`](crate::TagCache::search). Unset fields do not filter.
///
/// ```
/// use tagcache_client::Search;
///
/// let query = Search { prefix: Some("user:".into()), limit: Some(100), ..Default::default() };
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Search {
    /// Keys carrying at least one of these tags.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tag_any: Vec<String>,
    /// Keys carrying every one of these tags.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tag_all: Vec<String>,
    /// Keys starting with this text.
    #[serde(rename = "q", skip_serializing_if = "Option::is_none")]
    pub prefix: Option<String>,
    /// Keys matching this glob pattern (`*`, `?`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
    /// At most this many results.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<usize>,
}

fn null_as_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::deserialize(deserializer)?.unwrap_or_default())
}
