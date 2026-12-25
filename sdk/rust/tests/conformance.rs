//! Conformance tests (the checklist in sdk/README.md). They need a running server; see README.md.

use std::collections::HashMap;
use std::future::Future;
use std::time::Duration;

use tagcache_client::{Error, Mode, Search, SetOptions, TagCache};

const UNREACHABLE: &str = "http://127.0.0.1:1";

fn env(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.to_owned())
}

fn url() -> String {
    env("TAGCACHE_URL", "http://127.0.0.1:8888")
}

fn username() -> String {
    env("TAGCACHE_USERNAME", "admin")
}

fn password() -> String {
    env("TAGCACHE_PASSWORD", "password")
}

fn client() -> TagCache {
    TagCache::builder()
        .url(url())
        .basic_auth(username(), password())
        .build()
        .unwrap()
}

fn unreachable() -> TagCache {
    TagCache::builder()
        .url(UNREACHABLE)
        .timeout(Duration::from_secs(1))
        .build()
        .unwrap()
}

/// Runs `body` with a client and a key/tag prefix of its own (tests run in parallel).
/// Everything under the prefix is removed before and after, also when `body` panics.
async fn scoped<F, Fut>(name: &str, body: F)
where
    F: FnOnce(TagCache, String) -> Fut,
    Fut: Future<Output = ()> + Send + 'static,
{
    let cache = client();
    let prefix = format!("sdktest:rust:{name}:");
    purge(&cache, &prefix).await;
    let outcome = tokio::spawn(body(cache.clone(), prefix.clone())).await;
    purge(&cache, &prefix).await;
    if let Err(failure) = outcome {
        std::panic::resume_unwind(failure.into_panic());
    }
}

async fn purge(cache: &TagCache, prefix: &str) {
    let query = Search {
        prefix: Some(prefix.to_owned()),
        limit: Some(10_000),
        ..Default::default()
    };
    let keys: Vec<String> = cache
        .search(query)
        .await
        .unwrap()
        .into_iter()
        .map(|entry| entry.key)
        .collect();
    cache.delete_many(&keys).await.unwrap();
}

async fn set_tagged(cache: &TagCache, key: &str, tags: &[&String]) {
    cache
        .set_with(key, "x", SetOptions::new().tags(tags.iter().copied()))
        .await
        .unwrap();
}

async fn found(cache: &TagCache, query: Search) -> Vec<String> {
    sorted(
        cache
            .search(query)
            .await
            .unwrap()
            .into_iter()
            .map(|entry| entry.key),
    )
}

fn sorted(items: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut items: Vec<String> = items.into_iter().collect();
    items.sort();
    items
}

#[tokio::test]
async fn t01_values_are_returned_unchanged() {
    scoped("t01", |cache, p| async move {
        let key = p + "v";
        for value in ["hello", "42", r#"{"a":1}"#, "", "línea\n2"] {
            cache.set(&key, value).await.unwrap();
            assert_eq!(cache.get(&key).await.unwrap().as_deref(), Some(value));
        }
    })
    .await;
}

#[tokio::test]
async fn t02_missing_key() {
    scoped("t02", |cache, p| async move {
        let key = p + "missing";
        assert_eq!(cache.get(&key).await.unwrap(), None);
        assert!(!cache.delete(&key).await.unwrap());
    })
    .await;
}

#[tokio::test]
async fn t03_awkward_key() {
    scoped("t03", |cache, p| async move {
        let key = format!("{p}a/b c?d#e=ü%41");
        set_tagged(&cache, &key, &[&format!("{p}awkward")]).await;
        assert_eq!(cache.get(&key).await.unwrap().as_deref(), Some("x"));
        assert_eq!(cache.get_entry(&key).await.unwrap().unwrap().key, key);
        assert!(cache.delete(&key).await.unwrap());
        assert_eq!(cache.get(&key).await.unwrap(), None);
    })
    .await;
}

#[tokio::test]
async fn t04_add() {
    scoped("t04", |cache, p| async move {
        let key = p + "once";
        assert!(cache.add(&key, "first").await.unwrap());
        assert!(!cache.add(&key, "second").await.unwrap());
        assert_eq!(cache.get(&key).await.unwrap().as_deref(), Some("first"));
    })
    .await;
}

#[tokio::test]
async fn t05_counters() {
    scoped("t05", |cache, p| async move {
        let (n, word, tag) = (format!("{p}n"), format!("{p}word"), format!("{p}counters"));
        assert_eq!(cache.increment(&n, 1).await.unwrap(), 1);
        assert_eq!(cache.increment(&n, 10).await.unwrap(), 11);
        assert_eq!(cache.decrement(&n, 4).await.unwrap(), 7);
        assert_eq!(cache.get(&n).await.unwrap().as_deref(), Some("7"));

        cache.set(&word, "abc").await.unwrap();
        let refused = cache.increment(&word, 1).await;
        assert!(
            matches!(refused, Err(Error::InvalidRequest { .. })),
            "{refused:?}"
        );

        // Tags and ttl replace the key's own when given, and are left alone when not.
        let options = SetOptions::new().tags([&tag]).ttl(Duration::from_secs(60));
        assert_eq!(
            cache.increment_with(&n, 1, options.clone()).await.unwrap(),
            8
        );
        assert_eq!(cache.decrement_with(&n, 1, options).await.unwrap(), 7);
        assert_eq!(cache.increment(&n, 1).await.unwrap(), 8);
        let entry = cache.get_entry(&n).await.unwrap().unwrap();
        assert_eq!(entry.tags, [tag]);
        assert!(entry.ttl_ms.is_some_and(|ms| ms <= 60_000), "{entry:?}");
    })
    .await;
}

#[tokio::test]
async fn t06_ttl() {
    scoped("t06", |cache, p| async move {
        let (ttl, forever, brief) = (
            format!("{p}ttl"),
            format!("{p}forever"),
            format!("{p}brief"),
        );
        cache
            .set_with(&ttl, "x", SetOptions::new().ttl(Duration::from_secs(60)))
            .await
            .unwrap();
        let remaining = cache
            .get_entry(&ttl)
            .await
            .unwrap()
            .unwrap()
            .ttl_ms
            .unwrap();
        assert!(0 < remaining && remaining <= 60_000, "{remaining}");

        cache.set(&forever, "x").await.unwrap();
        assert_eq!(
            cache.get_entry(&forever).await.unwrap().unwrap().ttl_ms,
            None
        );

        cache
            .set_with(
                &brief,
                "x",
                SetOptions::new().ttl(Duration::from_millis(50)),
            )
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(cache.get(&brief).await.unwrap(), None);
    })
    .await;
}

#[tokio::test]
async fn t07_get_entry() {
    scoped("t07", |cache, p| async move {
        let (key, t1, t2) = (format!("{p}e"), format!("{p}t1"), format!("{p}t2"));
        cache
            .set_with(&key, "42", SetOptions::new().tags([&t1, &t2]))
            .await
            .unwrap();
        let entry = cache.get_entry(&key).await.unwrap().unwrap();
        assert_eq!(entry.key, key);
        assert_eq!(entry.value.as_deref(), Some("42"));
        assert_eq!(sorted(entry.tags), [t1, t2]);
        assert!(entry.created_ms.unwrap() > 0);
        assert_eq!(cache.get_entry(&(p + "missing")).await.unwrap(), None);
    })
    .await;
}

#[tokio::test]
async fn t08_get_many() {
    scoped("t08", |cache, p| async move {
        let (m1, m2, missing) = (format!("{p}m1"), format!("{p}m2"), format!("{p}missing"));
        cache.set(&m1, "1").await.unwrap();
        cache.set(&m2, r#"{"b":2}"#).await.unwrap();
        let values = cache.get_many(&[&m1, &m2, &missing]).await.unwrap();
        assert_eq!(
            values,
            HashMap::from([(m1, "1".to_owned()), (m2, r#"{"b":2}"#.to_owned())])
        );
    })
    .await;
}

#[tokio::test]
async fn t09_delete_many() {
    scoped("t09", |cache, p| async move {
        let (d1, d2, missing) = (format!("{p}d1"), format!("{p}d2"), format!("{p}missing"));
        cache.set(&d1, "x").await.unwrap();
        cache.set(&d2, "x").await.unwrap();
        assert_eq!(cache.delete_many(&[d1, d2, missing]).await.unwrap(), 2);
    })
    .await;
}

#[tokio::test]
async fn t10_invalidate_tag() {
    scoped("t10", |cache, p| async move {
        let (a, b, c) = (format!("{p}a"), format!("{p}b"), format!("{p}c"));
        let (red, blue) = (format!("{p}red"), format!("{p}blue"));
        set_tagged(&cache, &a, &[&red]).await;
        set_tagged(&cache, &b, &[&red, &blue]).await;
        set_tagged(&cache, &c, &[&blue]).await;
        assert_eq!(cache.invalidate_tag(&red).await.unwrap(), 2);
        let left = cache.get_many(&[&a, &b, &c]).await.unwrap();
        assert_eq!(left, HashMap::from([(c, "x".to_owned())]));
    })
    .await;
}

#[tokio::test]
async fn t11_invalidate_tags() {
    scoped("t11", |cache, p| async move {
        let keys = [format!("{p}a"), format!("{p}b"), format!("{p}c")];
        let (red, blue, green) = (format!("{p}red"), format!("{p}blue"), format!("{p}green"));
        let [a, b, c] = &keys;
        for mode in [Mode::All, Mode::Any] {
            set_tagged(&cache, a, &[&red]).await;
            set_tagged(&cache, b, &[&red, &blue]).await;
            set_tagged(&cache, c, &[&green]).await;
            let removed = cache.invalidate_tags(&[&red, &blue], mode).await.unwrap();
            let left = sorted(cache.get_many(&keys).await.unwrap().into_keys());
            match mode {
                Mode::All => assert_eq!((removed, left), (1, vec![a.clone(), c.clone()])),
                Mode::Any => assert_eq!((removed, left), (2, vec![c.clone()])),
            }
        }
    })
    .await;
}

#[tokio::test]
async fn t12_keys_by_tag() {
    scoped("t12", |cache, p| async move {
        let keys = [format!("{p}a"), format!("{p}b"), format!("{p}c")];
        let group = format!("{p}group");
        for key in &keys {
            set_tagged(&cache, key, &[&group]).await;
        }
        assert_eq!(sorted(cache.keys_by_tag(&group, None).await.unwrap()), keys);
        assert_eq!(cache.keys_by_tag(&group, Some(2)).await.unwrap().len(), 2);
    })
    .await;
}

#[tokio::test]
async fn t13_search() {
    scoped("t13", |cache, p| async move {
        let (s1, s2, other) = (format!("{p}s:1"), format!("{p}s:2"), format!("{p}other"));
        let (red, blue) = (format!("{p}red"), format!("{p}blue"));
        set_tagged(&cache, &s1, &[&red]).await;
        set_tagged(&cache, &s2, &[&red, &blue]).await;
        set_tagged(&cache, &other, &[&blue]).await;
        let both = vec![red.clone(), blue.clone()];

        let by_any = Search {
            tag_any: both.clone(),
            ..Default::default()
        };
        assert_eq!(found(&cache, by_any).await, [&*other, &*s1, &*s2]);
        let by_all = Search {
            tag_all: both.clone(),
            ..Default::default()
        };
        assert_eq!(found(&cache, by_all.clone()).await, [&*s2]);
        let by_prefix = Search {
            prefix: Some(format!("{p}s:")),
            ..Default::default()
        };
        assert_eq!(found(&cache, by_prefix).await, [&*s1, &*s2]);
        let by_pattern = Search {
            pattern: Some(format!("{p}s:?")),
            ..Default::default()
        };
        assert_eq!(found(&cache, by_pattern).await, [&*s1, &*s2]);
        let limited = Search {
            tag_any: both,
            limit: Some(2),
            ..Default::default()
        };
        assert_eq!(cache.search(limited).await.unwrap().len(), 2);

        let entry = cache.search(by_all).await.unwrap().remove(0);
        assert_eq!(entry.value, None);
        assert_eq!(sorted(entry.tags), [blue, red]);
    })
    .await;
}

#[tokio::test]
async fn t14_stats() {
    scoped("t14", |cache, p| async move {
        cache.set(&(p + "counted"), "x").await.unwrap();
        let stats = cache.stats().await.unwrap();
        assert!(stats.items >= 1 && stats.puts >= 1, "{stats:?}");
        assert!((0.0..=1.0).contains(&stats.hit_ratio), "{stats:?}");
    })
    .await;
}

#[tokio::test]
async fn t15_health() {
    assert!(client().health().await);
    assert!(
        TagCache::new(url() + "/").unwrap().health().await,
        "a trailing / is ignored"
    );
    assert!(!unreachable().health().await);
}

#[tokio::test]
async fn t16_errors() {
    let wrong = TagCache::builder()
        .url(url())
        .basic_auth(username(), "wrong-".to_owned() + &password());
    assert_eq!(
        wrong.build().unwrap().get("sdktest:rust:x").await,
        Err(Error::Unauthorized)
    );

    let refused = unreachable().get("sdktest:rust:x").await;
    assert!(matches!(refused, Err(Error::Connection(_))), "{refused:?}");

    let empty = Err(Error::InvalidRequest {
        code: "empty_key".to_owned(),
    });
    assert_eq!(client().get("").await, empty);
    assert_eq!(client().set("", "x").await, empty.clone().map(drop));

    let invalid_url = Error::InvalidRequest {
        code: "invalid_url".to_owned(),
    };
    assert_eq!(TagCache::new("localhost:8888").unwrap_err(), invalid_url);
}

#[tokio::test]
async fn t17_key_too_long() {
    let key = format!("sdktest:rust:{}", "k".repeat(1025));
    let refused = client().set(&key, "x").await;
    assert_eq!(
        refused,
        Err(Error::InvalidRequest {
            code: "key_too_long".to_owned()
        })
    );
}

#[tokio::test]
async fn t18_token() {
    scoped("t18", |_, p| async move {
        let login: serde_json::Value = reqwest::Client::new()
            .post(url() + "/auth/login")
            .json(&serde_json::json!({"username": username(), "password": password()}))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let cache = TagCache::builder()
            .url(url())
            .token(login["token"].as_str().unwrap())
            .build()
            .unwrap();
        let key = p + "tok";
        cache.set(&key, "x").await.unwrap();
        assert_eq!(cache.get(&key).await.unwrap().as_deref(), Some("x"));
    })
    .await;
}

#[tokio::test]
async fn t19_clones_share_the_client_across_tasks() {
    scoped("t19", |cache, p| async move {
        let tasks: Vec<_> = (0..8)
            .map(|i| {
                let (cache, key) = (cache.clone(), format!("{p}{i}"));
                tokio::spawn(async move {
                    cache.set(&key, "x").await.unwrap();
                    cache.get(&key).await.unwrap()
                })
            })
            .collect();
        for task in tasks {
            assert_eq!(task.await.unwrap().as_deref(), Some("x"));
        }
        assert!(
            !format!("{cache:?}").contains(&password()),
            "Debug must not print credentials"
        );
    })
    .await;
}
