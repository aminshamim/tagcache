"""Plain data returned by the client."""

from std.python import PythonObject


struct Entry(Copyable):
    """A stored key with its metadata. `value` is None in search results."""

    var key: String
    var value: Optional[String]
    var tags: List[String]
    var ttl_ms: Optional[Int]  # time remaining; None = never expires
    var created_ms: Optional[Int]  # Unix time in milliseconds

    def __init__(out self, entry: PythonObject) raises:
        """Copies a Python `tagcache.Entry`."""
        self.key = String(py=entry.key)
        self.value = optional_string(entry.value)
        self.tags = strings(entry.tags)
        self.ttl_ms = optional_int(entry.ttl_ms)
        self.created_ms = optional_int(entry.created_ms)


struct Stats(Copyable):
    """Server counters. Fields an older server does not report stay at zero."""

    var hits: Int
    var misses: Int
    var puts: Int
    var invalidations: Int
    var items: Int
    var bytes: Int
    var tags: Int
    var evictions: Int
    var used_memory: Int
    var max_memory: Int
    var hit_ratio: Float64
    var eviction_policy: String

    def __init__(out self, stats: PythonObject) raises:
        """Copies a Python `tagcache.Stats`."""
        self.hits = Int(py=stats.hits)
        self.misses = Int(py=stats.misses)
        self.puts = Int(py=stats.puts)
        self.invalidations = Int(py=stats.invalidations)
        self.items = Int(py=stats.items)
        self.bytes = Int(py=stats.bytes)
        self.tags = Int(py=stats.tags)
        self.evictions = Int(py=stats.evictions)
        self.used_memory = Int(py=stats.used_memory)
        self.max_memory = Int(py=stats.max_memory)
        self.hit_ratio = Float64(py=stats.hit_ratio)
        self.eviction_policy = String(py=stats.eviction_policy)


def optional_string(value: PythonObject) raises -> Optional[String]:
    if value is None:
        return None
    return String(py=value)


def optional_int(value: PythonObject) raises -> Optional[Int]:
    if value is None:
        return None
    return Int(py=value)


def strings(values: PythonObject) raises -> List[String]:
    var result = List[String]()
    for value in values:
        result.append(String(py=value))
    return result^
