"""Errors raised by the TagCache client. A missing key is never an error."""

from __future__ import annotations


class TagCacheError(Exception):
    """Base class for every error this library raises."""


class UnauthorizedError(TagCacheError):
    """The server rejected the credentials (HTTP 401)."""


class InvalidRequestError(TagCacheError):
    """The server refused the request. ``code`` is its reason, e.g. ``key_too_long``."""

    def __init__(self, code: str) -> None:
        super().__init__(code)
        self.code = code


class ServerError(TagCacheError):
    """The server answered with an unexpected HTTP status."""

    def __init__(self, status: int, body: str = "") -> None:
        super().__init__(f"HTTP {status}: {body[:200]}" if body else f"HTTP {status}")
        self.status = status


class ConnectionError(TagCacheError):  # noqa: A001 - mirrors the name used by every TagCache client
    """Could not reach the server, the request timed out, or the reply was not JSON."""
