//! Run with a TagCache server on localhost:  cargo run --example quickstart

use std::time::Duration;

use tagcache_client::{SetOptions, TagCache};

#[tokio::main]
async fn main() -> tagcache_client::Result<()> {
    let cache = TagCache::builder()
        .url("http://127.0.0.1:8888")
        .basic_auth("admin", "password")
        .build()?;

    // Store two users, tagged by what they belong to, for one minute.
    let minute = Duration::from_secs(60);
    let blue = SetOptions::new()
        .tags(["demo:users", "demo:team:blue"])
        .ttl(minute);
    let red = SetOptions::new()
        .tags(["demo:users", "demo:team:red"])
        .ttl(minute);
    cache
        .set_with("demo:user:1", r#"{"name":"Ada"}"#, blue)
        .await?;
    cache
        .set_with("demo:user:2", r#"{"name":"Lin"}"#, red)
        .await?;

    println!("{:?}", cache.get("demo:user:1").await?); // Some("{\"name\":\"Ada\"}")
    println!("{:?}", cache.keys_by_tag("demo:users", None).await?); // both keys, in no particular order

    // Team blue changed: drop everything that depended on it, in one call.
    println!("{}", cache.invalidate_tag("demo:team:blue").await?); // 1
    println!("{:?}", cache.get("demo:user:1").await?); // None
    println!("{:?}", cache.get_entry("demo:user:2").await?); // Some(Entry { key: "demo:user:2", .. })

    cache.invalidate_tag("demo:users").await?;
    Ok(())
}
