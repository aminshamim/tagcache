"""The TagCache client: a typed Mojo API over the Python `tagcache` client.

Mojo's standard library has no HTTP client, so the requests are made by the
reference Python client through Mojo's Python interoperability. Everything
that crosses this file's boundary is a Mojo type.
"""

from std.python import Python, PythonObject

from .errors import TagCacheError
from .models import Entry, Stats, optional_string, strings

# Python exceptions reach Mojo as a message without their type, so the Python
# side reports the outcome of each call as (kind, status, result or message).
comptime _GUARD = """
import tagcache

def call(method, *args, **kwargs):
    try:
        return "", 0, method(*args, **kwargs)
    except tagcache.TagCacheError as error:
        return type(error).__name__.removesuffix("Error"), getattr(error, "status", 0), str(error)
    except ValueError as error:
        return "InvalidRequest", 0, str(error)
"""


struct TagCache:
    """A connection to one TagCache server."""

    var _client: PythonObject
    var _call: PythonObject

    def __init__(
        out self,
        url: String = "http://127.0.0.1:8888",
        *,
        username: Optional[String] = None,
        password: Optional[String] = None,
        token: Optional[String] = None,
        timeout: Float64 = 5.0,
    ) raises:
        """Raises a plain `Error` if the Python `tagcache` package is missing or `url` is malformed.

        Args:
            url: Base URL of the server.
            username: With `password`, sent as HTTP Basic auth.
            password: See `username`.
            token: Sent as a bearer token instead of Basic auth when given.
            timeout: Seconds allowed per request (connect and read).
        """
        try:
            self._call = Python.evaluate(_GUARD, file=True, name="_tagcache_mojo").call
        except error:
            raise Error(
                "tagcache for Mojo needs the Python package 'tagcache' (see sdk/mojo/README.md): "
                + String(error)
            )
        self._client = Python.import_module("tagcache").TagCache(
            url,
            username=_or_none(username),
            password=_or_none(password),
            token=_or_none(token),
            timeout=timeout,
        )

    # ---- writing ---------------------------------------------------------------------

    def set(
        self, key: String, value: String, tags: List[String] = [], ttl: Optional[Float64] = None
    ) raises TagCacheError:
        """Store `value` under `key`, replacing what was there. `ttl` is in seconds."""
        _ = _ok(self._call(self._client.set, key, value, _list(tags), _or_none(ttl)))

    def add(
        self, key: String, value: String, tags: List[String] = [], ttl: Optional[Float64] = None
    ) raises TagCacheError -> Bool:
        """Store `value` only if `key` does not exist. True if it was stored."""
        return Bool(py=_ok(self._call(self._client.add, key, value, _list(tags), _or_none(ttl))))

    def increment(
        self,
        key: String,
        by: Int = 1,
        tags: List[String] = [],
        ttl: Optional[Float64] = None,
    ) raises TagCacheError -> Int:
        """Add `by` to a counter (created at `by` if missing) and return the new value.

        `tags` (when not empty) and `ttl` (when given) replace the key's tags and lifetime.
        """
        return Int(
            py=_ok(self._call(self._client.increment, key, by, _list_or_none(tags), _or_none(ttl)))
        )

    def decrement(
        self,
        key: String,
        by: Int = 1,
        tags: List[String] = [],
        ttl: Optional[Float64] = None,
    ) raises TagCacheError -> Int:
        """Subtract `by` from a counter and return the new value."""
        return Int(
            py=_ok(self._call(self._client.decrement, key, by, _list_or_none(tags), _or_none(ttl)))
        )

    # ---- reading ---------------------------------------------------------------------

    def get(self, key: String) raises TagCacheError -> Optional[String]:
        """The value stored under `key`, or None."""
        return optional_string(_ok(self._call(self._client.get, key)))

    def get_entry(self, key: String) raises TagCacheError -> Optional[Entry]:
        """The value with its tags, remaining lifetime and creation time, or None."""
        var entry = _ok(self._call(self._client.get_entry, key))
        if entry is None:
            return None
        return Entry(entry)

    def get_many(self, keys: List[String]) raises TagCacheError -> Dict[String, String]:
        """Values for the keys that exist; missing keys are left out."""
        var result = Dict[String, String]()
        for item in _ok(self._call(self._client.get_many, _list(keys))).items():
            result[String(py=item[0])] = String(py=item[1])
        return result^

    def keys_by_tag(
        self, tag: String, limit: Optional[Int] = None
    ) raises TagCacheError -> List[String]:
        """Names of the keys carrying `tag`."""
        return strings(_ok(self._call(self._client.keys_by_tag, tag, _or_none(limit))))

    def search(
        self,
        *,
        tag_any: List[String] = [],
        tag_all: List[String] = [],
        prefix: Optional[String] = None,
        pattern: Optional[String] = None,
        limit: Optional[Int] = None,
    ) raises TagCacheError -> List[Entry]:
        """Find keys by tags, key prefix or glob pattern. Entries come back without values.

        An empty `tag_any` or `tag_all` means no filter on tags.
        """
        var found = _ok(
            self._call(
                self._client.search,
                tag_any=_list_or_none(tag_any),
                tag_all=_list_or_none(tag_all),
                prefix=_or_none(prefix),
                pattern=_or_none(pattern),
                limit=_or_none(limit),
            )
        )
        var result = List[Entry]()
        for entry in found:
            result.append(Entry(entry))
        return result^

    # ---- removing --------------------------------------------------------------------

    def delete(self, key: String) raises TagCacheError -> Bool:
        """Remove one key. True if it existed."""
        return Bool(py=_ok(self._call(self._client.delete, key)))

    def delete_many(self, keys: List[String]) raises TagCacheError -> Int:
        """Remove several keys. Returns how many existed."""
        return Int(py=_ok(self._call(self._client.delete_many, _list(keys))))

    def invalidate_tag(self, tag: String) raises TagCacheError -> Int:
        """Remove every key carrying `tag`. Returns how many were removed."""
        return Int(py=_ok(self._call(self._client.invalidate_tag, tag)))

    def invalidate_tags(self, tags: List[String], mode: String = "any") raises TagCacheError -> Int:
        """Remove keys carrying any of `tags` (`mode="any"`) or all of them (`mode="all"`)."""
        return Int(py=_ok(self._call(self._client.invalidate_tags, _list(tags), mode)))

    def flush(self) raises TagCacheError -> Int:
        """Remove everything. Returns how many keys were removed."""
        return Int(py=_ok(self._call(self._client.flush)))

    # ---- server ----------------------------------------------------------------------

    def stats(self) raises TagCacheError -> Stats:
        """Hit/miss counters, item count and memory figures."""
        return Stats(_ok(self._call(self._client.stats)))

    def health(self) -> Bool:
        """True if the server is up. Never raises."""
        try:
            return Bool(py=self._client.health())
        except:
            return False


def _ok(reply: PythonObject) raises TagCacheError -> PythonObject:
    """The result inside a guarded call's reply, or the error it reports."""
    var kind = String(py=reply[0])
    if kind != "":
        raise TagCacheError(kind, String(py=reply[2]), Int(py=reply[1]))
    return reply[2]


def _list(values: List[String]) raises -> PythonObject:
    var result = Python.list()
    for value in values:
        result.append(value)
    return result^


def _list_or_none(values: List[String]) raises -> PythonObject:
    """An empty list stands for "not given"."""
    return _list(values) if values else Python.none()


def _or_none(value: Optional[String]) raises -> PythonObject:
    return PythonObject(value.value()) if value else Python.none()


def _or_none(value: Optional[Int]) raises -> PythonObject:
    return PythonObject(value.value()) if value else Python.none()


def _or_none(value: Optional[Float64]) raises -> PythonObject:
    return PythonObject(value.value()) if value else Python.none()
