"""Run with a TagCache server on localhost:  python examples/quickstart.py"""

import json

from tagcache import TagCache

cache = TagCache("http://127.0.0.1:8888", username="admin", password="password")

# Store two users, tagged by what they belong to, for one minute.
cache.set("demo:user:1", json.dumps({"name": "Ada"}), tags=["demo:users", "demo:team:blue"], ttl=60)
cache.set("demo:user:2", json.dumps({"name": "Lin"}), tags=["demo:users", "demo:team:red"], ttl=60)

print(json.loads(cache.get("demo:user:1")))        # {'name': 'Ada'}
print(cache.keys_by_tag("demo:users"))             # ['demo:user:1', 'demo:user:2'] (order not guaranteed)

# Team blue changed: drop everything that depended on it, in one call.
print(cache.invalidate_tag("demo:team:blue"))      # 1
print(cache.get("demo:user:1"))                    # None
print(cache.get_entry("demo:user:2"))              # Entry(key='demo:user:2', value=..., tags=[...], ttl_ms=...)

cache.invalidate_tag("demo:users")
