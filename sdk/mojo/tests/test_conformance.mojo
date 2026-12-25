"""Conformance tests (sdk/README.md checklist). Need a running server; see README."""

from std.os import getenv
from std.python import Python
from std.testing import TestSuite, assert_equal, assert_false, assert_true
from std.time import sleep

from tagcache import Entry, TagCache, TagCacheError

comptime P = "sdktest:mojo:"  # every key and tag these tests touch starts with this
comptime UNREACHABLE = "http://127.0.0.1:1"


def url() -> String:
    return getenv("TAGCACHE_URL", "http://127.0.0.1:8888")


def username() -> String:
    return getenv("TAGCACHE_USERNAME", "admin")


def password() -> String:
    return getenv("TAGCACHE_PASSWORD", "password")


def remove_test_keys() raises:
    var cache = TagCache(url(), username=username(), password=password())
    var keys = List[String]()
    for entry in cache.search(prefix=String(P), limit=10_000):
        keys.append(entry.key)
    _ = cache.delete_many(keys)


def fresh() raises -> TagCache:
    """A client for a server holding none of this suite's keys."""
    remove_test_keys()
    return TagCache(url(), username=username(), password=password())


def sorted_keys(cache: TagCache, keys: List[String]) raises -> List[String]:
    """Which of `keys` exist, sorted."""
    var found = List[String]()
    for key in cache.get_many(keys).keys():
        found.append(key)
    sort(found)
    return found^


def test_01_values_are_returned_unchanged() raises:
    var cache = fresh()
    var values: List[String] = ["hello", "42", '{"a":1}', "", "línea\n2"]
    for value in values:
        cache.set(P + "v", value)
        assert_equal(cache.get(P + "v").value(), value)


def test_02_missing_key() raises:
    var cache = fresh()
    assert_true(cache.get(P + "missing") is None)
    assert_false(cache.delete(P + "missing"))


def test_03_awkward_key() raises:
    var cache = fresh()
    var key = P + "a/b c?d#e=ü%41"
    cache.set(key, "x", tags=[P + "awkward"])
    assert_equal(cache.get(key).value(), "x")
    assert_equal(cache.get_entry(key).value().key, key)
    assert_true(cache.delete(key))
    assert_true(cache.get(key) is None)


def test_04_add() raises:
    var cache = fresh()
    assert_true(cache.add(P + "once", "first"))
    assert_false(cache.add(P + "once", "second"))
    assert_equal(cache.get(P + "once").value(), "first")


def test_05_counters() raises:
    var cache = fresh()
    assert_equal(cache.increment(P + "n"), 1)
    assert_equal(cache.increment(P + "n", 10), 11)
    assert_equal(cache.decrement(P + "n", 4), 7)
    assert_equal(cache.increment(P + "tagged", 2, tags=[P + "counters"], ttl=60.0), 2)
    assert_equal(cache.keys_by_tag(P + "counters"), [P + "tagged"])
    cache.set(P + "word", "abc")
    var raised = TagCacheError("", "")
    try:
        _ = cache.increment(P + "word")
    except TagCacheError as error:
        raised = error.copy()
    assert_equal(raised.kind, "InvalidRequest")


def test_06_ttl() raises:
    var cache = fresh()
    cache.set(P + "ttl", "x", ttl=60.0)
    var remaining = cache.get_entry(P + "ttl").value().ttl_ms.value()
    assert_true(0 < remaining and remaining <= 60_000)
    cache.set(P + "forever", "x")
    assert_true(cache.get_entry(P + "forever").value().ttl_ms is None)
    cache.set(P + "brief", "x", ttl=0.05)
    sleep(0.2)
    assert_true(cache.get(P + "brief") is None)


def test_07_get_entry() raises:
    var cache = fresh()
    cache.set(P + "e", "42", tags=[P + "t1", P + "t2"])
    var entry = cache.get_entry(P + "e").value().copy()
    sort(entry.tags)
    assert_equal(entry.key, P + "e")
    assert_equal(entry.value.value(), "42")
    assert_equal(entry.tags, [P + "t1", P + "t2"])
    assert_true(entry.created_ms.value() > 0)
    assert_true(cache.get_entry(P + "missing") is None)


def test_08_get_many() raises:
    var cache = fresh()
    cache.set(P + "m1", "1")
    cache.set(P + "m2", '{"b":2}')
    var found = cache.get_many([P + "m1", P + "m2", P + "missing"])
    assert_equal(len(found), 2)
    assert_equal(found[P + "m1"], "1")
    assert_equal(found[P + "m2"], '{"b":2}')


def test_09_delete_many() raises:
    var cache = fresh()
    cache.set(P + "d1", "x")
    cache.set(P + "d2", "x")
    assert_equal(cache.delete_many([P + "d1", P + "d2", P + "missing"]), 2)


def test_10_invalidate_tag() raises:
    var cache = fresh()
    cache.set(P + "a", "x", tags=[P + "red"])
    cache.set(P + "b", "x", tags=[P + "red", P + "blue"])
    cache.set(P + "c", "x", tags=[P + "blue"])
    assert_equal(cache.invalidate_tag(P + "red"), 2)
    assert_equal(sorted_keys(cache, [P + "a", P + "b", P + "c"]), [P + "c"])


def fill_colours(cache: TagCache) raises:
    cache.set(P + "a", "x", tags=[P + "red"])
    cache.set(P + "b", "x", tags=[P + "red", P + "blue"])
    cache.set(P + "c", "x", tags=[P + "green"])


def test_11_invalidate_tags() raises:
    var cache = fresh()
    fill_colours(cache)
    assert_equal(cache.invalidate_tags([P + "red", P + "blue"], mode="all"), 1)
    assert_equal(sorted_keys(cache, [P + "a", P + "b", P + "c"]), [P + "a", P + "c"])
    fill_colours(cache)
    assert_equal(cache.invalidate_tags([P + "red", P + "blue"]), 2)
    assert_equal(sorted_keys(cache, [P + "a", P + "b", P + "c"]), [P + "c"])
    var raised = TagCacheError("", "")
    try:
        _ = cache.invalidate_tags([P + "red"], mode="some")
    except TagCacheError as error:
        raised = error.copy()
    assert_equal(raised.kind, "InvalidRequest")


def test_12_keys_by_tag() raises:
    var cache = fresh()
    cache.set(P + "a", "x", tags=[P + "group"])
    cache.set(P + "b", "x", tags=[P + "group"])
    cache.set(P + "c", "x", tags=[P + "group"])
    var keys = cache.keys_by_tag(P + "group")
    sort(keys)
    assert_equal(keys, [P + "a", P + "b", P + "c"])
    assert_equal(len(cache.keys_by_tag(P + "group", limit=2)), 2)


def found_keys(entries: List[Entry]) -> List[String]:
    var keys = List[String]()
    for entry in entries:
        keys.append(entry.key)
    sort(keys)
    return keys^


def test_13_search() raises:
    var cache = fresh()
    cache.set(P + "s:1", "x", tags=[P + "red"])
    cache.set(P + "s:2", "x", tags=[P + "red", P + "blue"])
    cache.set(P + "other", "x", tags=[P + "blue"])
    assert_equal(
        found_keys(cache.search(tag_any=[P + "red", P + "blue"])),
        [P + "other", P + "s:1", P + "s:2"],
    )
    assert_equal(found_keys(cache.search(tag_all=[P + "red", P + "blue"])), [P + "s:2"])
    assert_equal(found_keys(cache.search(prefix=P + "s:")), [P + "s:1", P + "s:2"])
    assert_equal(found_keys(cache.search(pattern=P + "s:?")), [P + "s:1", P + "s:2"])
    var found = cache.search(tag_all=[P + "red", P + "blue"])[0].copy()
    sort(found.tags)
    assert_true(found.value is None)
    assert_equal(found.tags, [P + "blue", P + "red"])


def test_14_stats() raises:
    var cache = fresh()
    cache.set(P + "counted", "x")
    var stats = cache.stats()
    assert_true(stats.items >= 1)
    assert_true(stats.puts >= 1)
    assert_true(0.0 <= stats.hit_ratio and stats.hit_ratio <= 1.0)


def test_15_health() raises:
    assert_true(fresh().health())
    assert_false(TagCache(UNREACHABLE, timeout=1.0).health())


def kind_of_get(cache: TagCache, key: String) -> String:
    """The kind of error `get` raises, or "" when it succeeds."""
    try:
        _ = cache.get(key)
        return ""
    except TagCacheError as error:
        return error.kind


def test_16_errors() raises:
    var wrong = TagCache(url(), username=username(), password="wrong-" + password())
    assert_equal(kind_of_get(wrong, P + "x"), "Unauthorized")
    assert_equal(kind_of_get(TagCache(UNREACHABLE, timeout=1.0), P + "x"), "Connection")
    assert_equal(kind_of_get(fresh(), ""), "InvalidRequest")


def test_17_key_too_long() raises:
    var cache = fresh()
    var raised = TagCacheError("", "")
    try:
        cache.set(P + "k" * 1025, "x")
    except TagCacheError as error:
        raised = error.copy()
    assert_equal(raised.kind, "InvalidRequest")
    assert_equal(raised.message, "key_too_long")
    assert_equal(String(raised), "InvalidRequest: key_too_long")


def test_18_token() raises:
    remove_test_keys()
    # The login endpoint is not part of the client, so the test calls it through Python.
    var request = Python.import_module("urllib.request")
    var json = Python.import_module("json")
    var credentials = Python.dict()
    credentials["username"] = username()
    credentials["password"] = password()
    var headers = Python.dict()
    headers["Content-Type"] = "application/json"
    var login = request.Request(
        url() + "/auth/login", data=json.dumps(credentials).encode(), headers=headers
    )
    var token = String(py=json.load(request.urlopen(login, timeout=5))["token"])
    var cache = TagCache(url(), token=token)
    cache.set(P + "tok", "x")
    assert_equal(cache.get(P + "tok").value(), "x")


def main() raises:
    try:
        TestSuite.discover_tests[__functions_in_module()]().run()
    finally:
        remove_test_keys()
