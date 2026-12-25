"""Client for TagCache, the in-memory cache with tag-based invalidation.

    from tagcache import TagCache

    var cache = TagCache(username="admin", password="password")
    cache.set("user:42", "Ada", tags=["users"], ttl=60.0)
    cache.get("user:42")          # Optional("Ada")
    cache.invalidate_tag("users")

A typed Mojo API over the Python `tagcache` client, which does the HTTP work.
"""

from .client import TagCache
from .errors import TagCacheError
from .models import Entry, Stats
