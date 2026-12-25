//! Async client for [TagCache](https://github.com/aminshamim/tagcache), an in-memory
//! cache server with tag-based invalidation.
//!
//! ```no_run
//! use std::time::Duration;
//! use tagcache_client::{SetOptions, TagCache};
//!
//! #[tokio::main]
//! async fn main() -> tagcache_client::Result<()> {
//!     let cache = TagCache::builder()
//!         .url("http://127.0.0.1:8888")
//!         .basic_auth("admin", "password")
//!         .build()?;
//!
//!     let options = SetOptions::new().tags(["users", "tenant:7"]).ttl(Duration::from_secs(60));
//!     cache.set_with("user:42", r#"{"name":"Ada"}"#, options).await?;
//!
//!     assert_eq!(cache.get("user:42").await?.as_deref(), Some(r#"{"name":"Ada"}"#));
//!     cache.invalidate_tag("tenant:7").await?; // removes every key tagged tenant:7
//!     assert_eq!(cache.get("user:42").await?, None);
//!     Ok(())
//! }
//! ```
//!
//! Values are strings and are never parsed: storing `"42"` returns `"42"`.
//! A missing key is not an error: [`TagCache::get`] returns `None` and
//! [`TagCache::delete`] returns `false`.
//!
//! `https://` URLs need the `rustls` cargo feature.

#![warn(missing_docs)]

mod client;
mod error;
mod models;

pub use client::{Builder, TagCache};
pub use error::Error;
pub use models::{Entry, Mode, Search, SetOptions, Stats};

/// `Result` with this crate's [`Error`].
pub type Result<T> = std::result::Result<T, Error>;
