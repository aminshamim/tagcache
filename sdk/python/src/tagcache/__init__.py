"""Client for TagCache, the in-memory cache with tag-based invalidation.

    from tagcache import TagCache

    cache = TagCache(username="admin", password="password")
    cache.set("user:42", "Ada", tags=["users"], ttl=60)
    cache.get("user:42")          # "Ada"
    cache.invalidate_tag("users")
"""

from .client import TagCache
from .errors import ConnectionError, InvalidRequestError, ServerError, TagCacheError, UnauthorizedError
from .models import Entry, Stats

__all__ = [
    "TagCache",
    "Entry",
    "Stats",
    "TagCacheError",
    "UnauthorizedError",
    "InvalidRequestError",
    "ServerError",
    "ConnectionError",
]
__version__ = "1.0.8"
