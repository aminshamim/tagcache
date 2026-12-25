"""Conformance tests (sdk/README.md checklist). Need a running server; see README."""

import json
import os
import socket
import time
import unittest
import urllib.request

from tagcache import ConnectionError, InvalidRequestError, TagCache, TagCacheError, UnauthorizedError

URL = os.environ.get("TAGCACHE_URL", "http://127.0.0.1:8888")
USERNAME = os.environ.get("TAGCACHE_USERNAME", "admin")
PASSWORD = os.environ.get("TAGCACHE_PASSWORD", "password")
P = "sdktest:python:"  # every key and tag these tests touch starts with this
UNREACHABLE = "http://127.0.0.1:1"


class Conformance(unittest.TestCase):
    def setUp(self):
        self.cache = TagCache(URL, username=USERNAME, password=PASSWORD)
        self.addCleanup(self.cache.close)
        self.addCleanup(self._remove_test_keys)
        self._remove_test_keys()

    def _remove_test_keys(self):
        self.cache.delete_many([entry.key for entry in self.cache.search(prefix=P, limit=10_000)])

    def test_01_values_are_returned_unchanged(self):
        for value in ("hello", "42", '{"a":1}', "", "línea\n2"):
            self.cache.set(P + "v", value)
            self.assertEqual(self.cache.get(P + "v"), value)

    def test_02_missing_key(self):
        self.assertIsNone(self.cache.get(P + "missing"))
        self.assertFalse(self.cache.delete(P + "missing"))

    def test_03_awkward_key(self):
        key = P + "a/b c?d#e=ü%41"
        self.cache.set(key, "x", tags=[P + "awkward"])
        self.assertEqual(self.cache.get(key), "x")
        self.assertEqual(self.cache.get_entry(key).key, key)
        self.assertTrue(self.cache.delete(key))
        self.assertIsNone(self.cache.get(key))

    def test_04_add(self):
        self.assertTrue(self.cache.add(P + "once", "first"))
        self.assertFalse(self.cache.add(P + "once", "second"))
        self.assertEqual(self.cache.get(P + "once"), "first")

    def test_05_counters(self):
        self.assertEqual(self.cache.increment(P + "n"), 1)
        self.assertEqual(self.cache.increment(P + "n", 10), 11)
        self.assertEqual(self.cache.decrement(P + "n", 4), 7)
        self.cache.set(P + "word", "abc")
        with self.assertRaises(InvalidRequestError):
            self.cache.increment(P + "word")

    def test_06_ttl(self):
        self.cache.set(P + "ttl", "x", ttl=60)
        remaining = self.cache.get_entry(P + "ttl").ttl_ms
        self.assertTrue(0 < remaining <= 60_000, remaining)
        self.assertIsNone(self.cache.get_entry(self._set_forever()).ttl_ms)
        self.cache.set(P + "brief", "x", ttl=0.05)
        time.sleep(0.2)
        self.assertIsNone(self.cache.get(P + "brief"))

    def _set_forever(self):
        self.cache.set(P + "forever", "x")
        return P + "forever"

    def test_07_get_entry(self):
        self.cache.set(P + "e", "42", tags=[P + "t1", P + "t2"])
        entry = self.cache.get_entry(P + "e")
        self.assertEqual((entry.key, entry.value, sorted(entry.tags)), (P + "e", "42", [P + "t1", P + "t2"]))
        self.assertGreater(entry.created_ms, 0)
        self.assertIsNone(self.cache.get_entry(P + "missing"))

    def test_08_get_many(self):
        self.cache.set(P + "m1", "1")
        self.cache.set(P + "m2", '{"b":2}')
        self.assertEqual(self.cache.get_many([P + "m1", P + "m2", P + "missing"]), {P + "m1": "1", P + "m2": '{"b":2}'})

    def test_09_delete_many(self):
        self.cache.set(P + "d1", "x")
        self.cache.set(P + "d2", "x")
        self.assertEqual(self.cache.delete_many([P + "d1", P + "d2", P + "missing"]), 2)

    def test_10_invalidate_tag(self):
        self.cache.set(P + "a", "x", tags=[P + "red"])
        self.cache.set(P + "b", "x", tags=[P + "red", P + "blue"])
        self.cache.set(P + "c", "x", tags=[P + "blue"])
        self.assertEqual(self.cache.invalidate_tag(P + "red"), 2)
        self.assertEqual(self.cache.get_many([P + "a", P + "b", P + "c"]), {P + "c": "x"})

    def test_11_invalidate_tags(self):
        def fill():
            self.cache.set(P + "a", "x", tags=[P + "red"])
            self.cache.set(P + "b", "x", tags=[P + "red", P + "blue"])
            self.cache.set(P + "c", "x", tags=[P + "green"])

        fill()
        self.assertEqual(self.cache.invalidate_tags([P + "red", P + "blue"], mode="all"), 1)
        self.assertEqual(sorted(self.cache.get_many([P + "a", P + "b", P + "c"])), [P + "a", P + "c"])
        fill()
        self.assertEqual(self.cache.invalidate_tags([P + "red", P + "blue"]), 2)
        self.assertEqual(list(self.cache.get_many([P + "a", P + "b", P + "c"])), [P + "c"])

    def test_12_keys_by_tag(self):
        for name in "abc":
            self.cache.set(P + name, "x", tags=[P + "group"])
        self.assertEqual(sorted(self.cache.keys_by_tag(P + "group")), [P + "a", P + "b", P + "c"])
        self.assertEqual(len(self.cache.keys_by_tag(P + "group", limit=2)), 2)

    def test_13_search(self):
        self.cache.set(P + "s:1", "x", tags=[P + "red"])
        self.cache.set(P + "s:2", "x", tags=[P + "red", P + "blue"])
        self.cache.set(P + "other", "x", tags=[P + "blue"])
        keys = lambda **query: sorted(entry.key for entry in self.cache.search(**query))  # noqa: E731
        self.assertEqual(keys(tag_any=[P + "red", P + "blue"]), [P + "other", P + "s:1", P + "s:2"])
        self.assertEqual(keys(tag_all=[P + "red", P + "blue"]), [P + "s:2"])
        self.assertEqual(keys(prefix=P + "s:"), [P + "s:1", P + "s:2"])
        self.assertEqual(keys(pattern=P + "s:?"), [P + "s:1", P + "s:2"])
        found = self.cache.search(tag_all=[P + "red", P + "blue"])[0]
        self.assertIsNone(found.value)
        self.assertEqual(sorted(found.tags), [P + "blue", P + "red"])

    def test_14_stats(self):
        self.cache.set(P + "counted", "x")
        stats = self.cache.stats()
        self.assertGreaterEqual(stats.items, 1)
        self.assertGreaterEqual(stats.puts, 1)
        self.assertTrue(0.0 <= stats.hit_ratio <= 1.0)

    def test_15_health(self):
        self.assertTrue(self.cache.health())
        self.assertFalse(TagCache(UNREACHABLE, timeout=1).health())

    def test_16_errors(self):
        with self.assertRaises(UnauthorizedError):
            TagCache(URL, username=USERNAME, password="wrong-" + PASSWORD).get(P + "x")
        with self.assertRaises(ConnectionError):
            TagCache(UNREACHABLE, timeout=1).get(P + "x")
        with self.assertRaises(InvalidRequestError):
            self.cache.get("")
        self.assertTrue(issubclass(ConnectionError, TagCacheError))

    def test_17_key_too_long(self):
        with self.assertRaises(InvalidRequestError) as raised:
            self.cache.set(P + "k" * 1025, "x")
        self.assertEqual(raised.exception.code, "key_too_long")

    def test_18_token(self):
        login = urllib.request.Request(
            URL + "/auth/login",
            data=json.dumps({"username": USERNAME, "password": PASSWORD}).encode(),
            headers={"Content-Type": "application/json"},
        )
        with urllib.request.urlopen(login, timeout=5) as response:
            token = json.load(response)["token"]
        cache = TagCache(URL, token=token)
        cache.set(P + "tok", "x")
        self.assertEqual(cache.get(P + "tok"), "x")

    def test_19_connection_is_reused_and_recovers(self):
        self.cache.get(P + "x")
        first = self.cache._local.connection
        self.cache.get(P + "x")
        self.assertIs(self.cache._local.connection, first)
        first.sock.shutdown(socket.SHUT_RDWR)  # the connection died while idle, as after a server-side timeout
        self.assertIsNone(self.cache.get(P + "x"))


if __name__ == "__main__":
    unittest.main()
