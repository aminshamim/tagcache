"""Quickstart. Run with a TagCache server on localhost (see README.md).

    PYTHONPATH=../python/src mojo run -I . examples/quickstart.mojo
"""

from tagcache import TagCache


def main() raises:
    var cache = TagCache("http://127.0.0.1:8888", username="admin", password="password")

    # Store two users, tagged by what they belong to, for one minute.
    cache.set("demo:user:1", '{"name":"Ada"}', tags=["demo:users", "demo:team:blue"], ttl=60.0)
    cache.set("demo:user:2", '{"name":"Lin"}', tags=["demo:users", "demo:team:red"], ttl=60.0)

    print(cache.get("demo:user:1").value())  # {"name":"Ada"}
    print(cache.keys_by_tag("demo:users"))  # [demo:user:1, demo:user:2] (order not guaranteed)

    # Team blue changed: drop everything that depended on it, in one call.
    print(cache.invalidate_tag("demo:team:blue"))  # 1
    print(cache.get("demo:user:1") is None)  # True

    var entry = cache.get_entry("demo:user:2").value().copy()
    print(entry.key, entry.value.value(), entry.tags, entry.ttl_ms.value())

    _ = cache.invalidate_tag("demo:users")
