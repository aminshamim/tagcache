"""Plain data returned by the client."""

from __future__ import annotations

from dataclasses import dataclass, field, fields
from typing import Any, Mapping, Optional


@dataclass(frozen=True)
class Entry:
    """A stored key with its metadata. ``value`` is None in search results."""

    key: str
    value: Optional[str] = None
    tags: list[str] = field(default_factory=list)
    ttl_ms: Optional[int] = None  # time remaining; None = never expires
    created_ms: Optional[int] = None  # Unix time in milliseconds

    @classmethod
    def from_json(cls, data: Mapping[str, Any]) -> "Entry":
        return cls(
            key=data["key"],
            value=data.get("value"),
            tags=list(data.get("tags") or []),
            ttl_ms=data.get("ttl_ms"),
            created_ms=data.get("created_ms"),
        )


@dataclass(frozen=True)
class Stats:
    """Server counters. Fields an older server does not report stay at zero."""

    hits: int = 0
    misses: int = 0
    puts: int = 0
    invalidations: int = 0
    items: int = 0
    bytes: int = 0
    tags: int = 0
    evictions: int = 0
    used_memory: int = 0
    max_memory: int = 0
    hit_ratio: float = 0.0
    eviction_policy: str = ""

    @classmethod
    def from_json(cls, data: Mapping[str, Any]) -> "Stats":
        return cls(**{f.name: data[f.name] for f in fields(cls) if data.get(f.name) is not None})
