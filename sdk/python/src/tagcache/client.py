"""The TagCache client. Standard library only."""

from __future__ import annotations

import base64
import http.client
import json
import math
import socket
import threading
from typing import Any, Iterable, Optional, Sequence
from urllib.parse import quote, urlencode, urlsplit

from .errors import ConnectionError, InvalidRequestError, ServerError, TagCacheError, UnauthorizedError
from .models import Entry, Stats

__all__ = ["TagCache"]


class TagCache:
    """A connection to one TagCache server.

    Safe to share between threads: each thread keeps its own keep-alive connection.

    :param url: base URL of the server.
    :param username: with ``password``, sent as HTTP Basic auth.
    :param token: sent as a bearer token instead of Basic auth when given.
    :param timeout: seconds allowed per request (connect and read).
    """

    def __init__(
        self,
        url: str = "http://127.0.0.1:8888",
        *,
        username: Optional[str] = None,
        password: Optional[str] = None,
        token: Optional[str] = None,
        timeout: float = 5.0,
    ) -> None:
        parts = urlsplit(url)
        if parts.scheme not in ("http", "https") or not parts.hostname:
            raise ValueError(f"url must look like http://host:port, got {url!r}")
        self._https = parts.scheme == "https"
        self._host = parts.hostname
        self._port = parts.port
        self._prefix = parts.path.rstrip("/")
        self._timeout = timeout
        self._headers = {"Accept": "application/json", "Content-Type": "application/json"}
        if token:
            self._headers["Authorization"] = f"Bearer {token}"
        elif username is not None and password is not None:
            credentials = base64.b64encode(f"{username}:{password}".encode()).decode("ascii")
            self._headers["Authorization"] = f"Basic {credentials}"
        self._local = threading.local()

    # ---- writing -------------------------------------------------------------------------

    def set(self, key: str, value: str, tags: Sequence[str] = (), ttl: Optional[float] = None) -> None:
        """Store ``value`` under ``key``, replacing what was there. ``ttl`` is in seconds."""
        self._post("/put", _write_body(key, value, tags, ttl))

    def add(self, key: str, value: str, tags: Sequence[str] = (), ttl: Optional[float] = None) -> bool:
        """Store ``value`` only if ``key`` does not exist. True if it was stored."""
        return bool(self._post("/add", _write_body(key, value, tags, ttl)).get("added"))

    def increment(
        self, key: str, by: int = 1, tags: Optional[Sequence[str]] = None, ttl: Optional[float] = None
    ) -> int:
        """Add ``by`` to a counter (created at ``by`` if missing) and return the new value."""
        return self._count("/incr", key, by, tags, ttl)

    def decrement(
        self, key: str, by: int = 1, tags: Optional[Sequence[str]] = None, ttl: Optional[float] = None
    ) -> int:
        """Subtract ``by`` from a counter and return the new value."""
        return self._count("/decr", key, by, tags, ttl)

    # ---- reading -------------------------------------------------------------------------

    def get(self, key: str) -> Optional[str]:
        """The value stored under ``key``, or None."""
        return self._request("GET", "/get/" + _segment(key)).get("value")

    def get_entry(self, key: str) -> Optional[Entry]:
        """The value with its tags, remaining lifetime and creation time, or None."""
        data = self._request("GET", "/keys/" + _segment(key) + "?raw=true")
        return None if data.get("error") == "not_found" else Entry.from_json(data)

    def get_many(self, keys: Iterable[str]) -> dict[str, str]:
        """Values for the keys that exist; missing keys are left out."""
        items = self._post("/keys/bulk/get", {"keys": list(keys), "raw": True}).get("items") or []
        return {item["key"]: item["value"] for item in items}

    def keys_by_tag(self, tag: str, limit: Optional[int] = None) -> list[str]:
        """Names of the keys carrying ``tag``."""
        query = {"tag": tag} if limit is None else {"tag": tag, "limit": limit}
        return list(self._request("GET", "/keys-by-tag?" + urlencode(query)).get("keys") or [])

    def search(
        self,
        *,
        tag_any: Optional[Sequence[str]] = None,
        tag_all: Optional[Sequence[str]] = None,
        prefix: Optional[str] = None,
        pattern: Optional[str] = None,
        limit: Optional[int] = None,
    ) -> list[Entry]:
        """Find keys by tags, key prefix or glob pattern. Entries come back without values."""
        body = {"tag_any": tag_any, "tag_all": tag_all, "q": prefix, "pattern": pattern, "limit": limit}
        found = self._post("/search", {name: _plain(value) for name, value in body.items() if value is not None})
        return [Entry.from_json(item) for item in found.get("keys") or []]

    # ---- removing ------------------------------------------------------------------------

    def delete(self, key: str) -> bool:
        """Remove one key. True if it existed."""
        _check_key(key)
        return bool(self._post("/invalidate-key", {"key": key}).get("success"))

    def delete_many(self, keys: Iterable[str]) -> int:
        """Remove several keys. Returns how many existed."""
        return int(self._post("/invalidate/keys", {"keys": list(keys)}).get("count") or 0)

    def invalidate_tag(self, tag: str) -> int:
        """Remove every key carrying ``tag``. Returns how many were removed."""
        return int(self._post("/invalidate-tag", {"tag": tag}).get("count") or 0)

    def invalidate_tags(self, tags: Sequence[str], mode: str = "any") -> int:
        """Remove keys carrying any of ``tags`` (``mode="any"``) or all of them (``mode="all"``)."""
        if mode not in ("any", "all"):
            raise ValueError('mode must be "any" or "all"')
        return int(self._post("/invalidate/tags", {"tags": list(tags), "mode": mode}).get("count") or 0)

    def flush(self) -> int:
        """Remove everything. Returns how many keys were removed."""
        return int(self._post("/flush", None).get("count") or 0)

    # ---- server --------------------------------------------------------------------------

    def stats(self) -> Stats:
        """Hit/miss counters, item count and memory figures."""
        return Stats.from_json(self._request("GET", "/stats"))

    def health(self) -> bool:
        """True if the server is up. Never raises for an unreachable server."""
        try:
            return self._request("GET", "/health").get("status") == "ok"
        except TagCacheError:
            return False

    def close(self) -> None:
        """Close this thread's connection. The client can still be used afterwards."""
        connection = getattr(self._local, "connection", None)
        if connection is not None:
            connection.close()
            self._local.connection = None

    def __enter__(self) -> "TagCache":
        return self

    def __exit__(self, *_: object) -> None:
        self.close()

    # ---- plumbing ------------------------------------------------------------------------

    def _count(self, path: str, key: str, by: int, tags: Optional[Sequence[str]], ttl: Optional[float]) -> int:
        _check_key(key)
        body: dict[str, Any] = {"key": key, "by": by}
        if tags is not None:
            body["tags"] = list(tags)
        if ttl is not None:
            body["ttl_ms"] = _ttl_ms(ttl)
        return int(self._post(path, body)["value"])

    def _post(self, path: str, body: Optional[dict[str, Any]]) -> dict[str, Any]:
        return self._request("POST", path, body)

    def _request(self, method: str, path: str, body: Optional[dict[str, Any]] = None) -> dict[str, Any]:
        payload = None if body is None else json.dumps(body).encode()
        status, raw = self._send(method, self._prefix + path, payload)
        text = raw.decode("utf-8", "replace")
        if status == 401:
            raise UnauthorizedError("the server rejected the credentials")
        try:
            data = json.loads(text) if text else {}
        except ValueError:
            data = None
        if not isinstance(data, dict):
            if 200 <= status < 300:
                raise ConnectionError(f"expected a JSON object from {path}, got: {text[:200]}")
            raise ServerError(status, text)
        if status == 400 or (200 <= status < 300 and data.get("ok") is False):
            raise InvalidRequestError(str(data.get("error") or "invalid_request"))
        if not 200 <= status < 300:
            raise ServerError(status, text)
        return data

    def _send(self, method: str, path: str, payload: Optional[bytes]) -> tuple[int, bytes]:
        # A kept-alive connection may have been closed by the server while idle. That shows up as
        # a failure before any response byte arrives, so retrying once on a new connection is safe.
        for attempt in (1, 2):
            connection = getattr(self._local, "connection", None)
            reused = connection is not None
            if connection is None:
                factory = http.client.HTTPSConnection if self._https else http.client.HTTPConnection
                connection = self._local.connection = factory(self._host, self._port, timeout=self._timeout)
            try:
                connection.request(method, path, body=payload, headers=self._headers)
                response = connection.getresponse()
                return response.status, response.read()
            except (http.client.RemoteDisconnected, BrokenPipeError, ConnectionResetError) as error:
                self.close()
                if not reused or attempt == 2:
                    raise ConnectionError(f"lost the connection to TagCache: {error}") from error
            except (OSError, http.client.HTTPException, socket.timeout) as error:
                self.close()
                raise ConnectionError(f"cannot reach TagCache at {self._host}:{self._port}: {error}") from error
        raise AssertionError("unreachable")


def _check_key(key: str) -> None:
    if not key:
        raise InvalidRequestError("empty_key")


def _segment(key: str) -> str:
    """``key`` percent-encoded as a single URL path segment."""
    _check_key(key)
    return quote(key, safe="")


def _ttl_ms(ttl: float) -> int:
    return max(1, math.ceil(ttl * 1000))


def _plain(value: Any) -> Any:
    return list(value) if isinstance(value, (tuple, set, frozenset)) else value


def _write_body(key: str, value: str, tags: Sequence[str], ttl: Optional[float]) -> dict[str, Any]:
    _check_key(key)
    if not isinstance(value, str):
        raise TypeError(f"value must be str, got {type(value).__name__}; serialise it first (e.g. json.dumps)")
    body: dict[str, Any] = {"key": key, "value": value, "tags": list(tags)}
    if ttl is not None:
        body["ttl_ms"] = _ttl_ms(ttl)
    return body
