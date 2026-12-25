// Conformance tests (sdk/README.md checklist), run against the built package.
// Need a running server; see README.

import assert from "node:assert/strict";
import { once } from "node:events";
import { createServer } from "node:http";
import { afterEach, beforeEach, test } from "node:test";
import { setTimeout as sleep } from "node:timers/promises";

import {
  ConnectionError,
  InvalidRequestError,
  ServerError,
  TagCache,
  TagCacheError,
  UnauthorizedError,
} from "../dist/index.js";

const URL = process.env.TAGCACHE_URL ?? "http://127.0.0.1:8888";
const USERNAME = process.env.TAGCACHE_USERNAME ?? "admin";
const PASSWORD = process.env.TAGCACHE_PASSWORD ?? "password";
const P = "sdktest:javascript:"; // every key and tag these tests touch starts with this
const UNREACHABLE = "http://127.0.0.1:1";

const cache = new TagCache({ url: URL, username: USERNAME, password: PASSWORD });

async function removeTestKeys() {
  await cache.deleteMany((await cache.search({ prefix: P, limit: 10_000 })).map((entry) => entry.key));
}
beforeEach(removeTestKeys);
afterEach(removeTestKeys);

const sorted = (values) => [...values].sort();

test("01 values are returned unchanged", async () => {
  for (const value of ["hello", "42", '{"a":1}', "", "línea\n2"]) {
    await cache.set(P + "v", value);
    assert.equal(await cache.get(P + "v"), value);
  }
});

test("02 missing key", async () => {
  assert.equal(await cache.get(P + "missing"), null);
  assert.equal(await cache.delete(P + "missing"), false);
});

test("03 awkward key", async () => {
  const key = P + "a/b c?d#e=ü%41";
  await cache.set(key, "x", { tags: [P + "awkward"] });
  assert.equal(await cache.get(key), "x");
  assert.equal((await cache.getEntry(key)).key, key);
  assert.equal(await cache.delete(key), true);
  assert.equal(await cache.get(key), null);
});

test("04 add", async () => {
  assert.equal(await cache.add(P + "once", "first"), true);
  assert.equal(await cache.add(P + "once", "second"), false);
  assert.equal(await cache.get(P + "once"), "first");
});

test("05 counters", async () => {
  assert.equal(await cache.increment(P + "n"), 1);
  assert.equal(await cache.increment(P + "n", 10), 11);
  assert.equal(await cache.decrement(P + "n", 4), 7);
  assert.equal(await cache.get(P + "n"), "7");
  await cache.set(P + "word", "abc");
  await assert.rejects(cache.increment(P + "word"), InvalidRequestError);
});

test("05b counter options replace tags and lifetime only when given", async () => {
  await cache.increment(P + "n", 1, { tags: [P + "counted"], ttl: 60 });
  await cache.increment(P + "n");
  const entry = await cache.getEntry(P + "n");
  assert.deepEqual(entry.tags, [P + "counted"]);
  assert.ok(entry.ttlMs > 0 && entry.ttlMs <= 60_000, String(entry.ttlMs));
});

test("06 ttl", async () => {
  await cache.set(P + "ttl", "x", { ttl: 60 });
  const remaining = (await cache.getEntry(P + "ttl")).ttlMs;
  assert.ok(remaining > 0 && remaining <= 60_000, String(remaining));
  await cache.set(P + "forever", "x");
  assert.equal((await cache.getEntry(P + "forever")).ttlMs, null);
  await cache.set(P + "brief", "x", { ttl: 0.05 });
  await sleep(200);
  assert.equal(await cache.get(P + "brief"), null);
});

test("07 getEntry", async () => {
  await cache.set(P + "e", "42", { tags: [P + "t1", P + "t2"] });
  const entry = await cache.getEntry(P + "e");
  assert.equal(entry.key, P + "e");
  assert.equal(entry.value, "42");
  assert.deepEqual(sorted(entry.tags), [P + "t1", P + "t2"]);
  assert.ok(entry.createdMs > 0);
  assert.equal(await cache.getEntry(P + "missing"), null);
});

test("08 getMany", async () => {
  await cache.set(P + "m1", "1");
  await cache.set(P + "m2", '{"b":2}');
  const found = await cache.getMany([P + "m1", P + "m2", P + "missing"]);
  assert.ok(found instanceof Map);
  assert.deepEqual(Object.fromEntries(found), { [P + "m1"]: "1", [P + "m2"]: '{"b":2}' });
});

test("09 deleteMany", async () => {
  await cache.set(P + "d1", "x");
  await cache.set(P + "d2", "x");
  assert.equal(await cache.deleteMany([P + "d1", P + "d2", P + "missing"]), 2);
});

test("10 invalidateTag", async () => {
  await cache.set(P + "a", "x", { tags: [P + "red"] });
  await cache.set(P + "b", "x", { tags: [P + "red", P + "blue"] });
  await cache.set(P + "c", "x", { tags: [P + "blue"] });
  assert.equal(await cache.invalidateTag(P + "red"), 2);
  assert.deepEqual([...(await cache.getMany([P + "a", P + "b", P + "c"]))], [[P + "c", "x"]]);
});

test("11 invalidateTags", async () => {
  const fill = async () => {
    await cache.set(P + "a", "x", { tags: [P + "red"] });
    await cache.set(P + "b", "x", { tags: [P + "red", P + "blue"] });
    await cache.set(P + "c", "x", { tags: [P + "green"] });
  };
  const left = async () => sorted((await cache.getMany([P + "a", P + "b", P + "c"])).keys());

  await fill();
  assert.equal(await cache.invalidateTags([P + "red", P + "blue"], "all"), 1);
  assert.deepEqual(await left(), [P + "a", P + "c"]);
  await fill();
  assert.equal(await cache.invalidateTags([P + "red", P + "blue"]), 2);
  assert.deepEqual(await left(), [P + "c"]);
  await assert.rejects(cache.invalidateTags([P + "red"], "some"), TypeError);
});

test("12 keysByTag", async () => {
  for (const name of "abc") await cache.set(P + name, "x", { tags: [P + "group"] });
  assert.deepEqual(sorted(await cache.keysByTag(P + "group")), [P + "a", P + "b", P + "c"]);
  assert.equal((await cache.keysByTag(P + "group", 2)).length, 2);
});

test("13 search", async () => {
  await cache.set(P + "s:1", "x", { tags: [P + "red"] });
  await cache.set(P + "s:2", "x", { tags: [P + "red", P + "blue"] });
  await cache.set(P + "other", "x", { tags: [P + "blue"] });
  const keys = async (query) => sorted((await cache.search(query)).map((entry) => entry.key));
  assert.deepEqual(await keys({ tagAny: [P + "red", P + "blue"] }), [P + "other", P + "s:1", P + "s:2"]);
  assert.deepEqual(await keys({ tagAll: [P + "red", P + "blue"] }), [P + "s:2"]);
  assert.deepEqual(await keys({ prefix: P + "s:" }), [P + "s:1", P + "s:2"]);
  assert.deepEqual(await keys({ pattern: P + "s:?" }), [P + "s:1", P + "s:2"]);
  assert.equal((await cache.search({ prefix: P, limit: 2 })).length, 2);
  const [found] = await cache.search({ tagAll: [P + "red", P + "blue"] });
  assert.equal(found.value, null);
  assert.deepEqual(sorted(found.tags), [P + "blue", P + "red"]);
});

test("14 stats", async () => {
  await cache.set(P + "counted", "x");
  const stats = await cache.stats();
  assert.ok(stats.items >= 1);
  assert.ok(stats.puts >= 1);
  assert.ok(stats.hitRatio >= 0 && stats.hitRatio <= 1);
  for (const name of ["hits", "misses", "invalidations", "bytes", "tags", "evictions", "usedMemory", "maxMemory"]) {
    assert.equal(typeof stats[name], "number", name);
  }
  assert.equal(typeof stats.evictionPolicy, "string");
});

test("15 health", async () => {
  assert.equal(await cache.health(), true);
  assert.equal(await new TagCache({ url: URL }).health(), true); // no credentials needed
  assert.equal(await new TagCache({ url: UNREACHABLE, timeout: 1 }).health(), false);
});

test("16 errors", async () => {
  const wrong = new TagCache({ url: URL, username: USERNAME, password: "wrong-" + PASSWORD });
  await assert.rejects(wrong.get(P + "x"), UnauthorizedError);
  await assert.rejects(new TagCache({ url: UNREACHABLE, timeout: 1 }).get(P + "x"), ConnectionError);
  await assert.rejects(cache.get(""), (error) => error instanceof InvalidRequestError && error.code === "empty_key");
  await assert.rejects(cache.set(P + "n", 42), TypeError);
  assert.throws(() => new TagCache({ url: "localhost:8888" }), TypeError);
  for (const kind of [UnauthorizedError, InvalidRequestError, ServerError, ConnectionError]) {
    assert.ok(kind.prototype instanceof TagCacheError, kind.name);
  }
});

test("16b replies the server should never send", async (t) => {
  // A local stand-in, so these cases do not depend on how the real server misbehaves.
  const replies = {
    "/get/slow": () => {}, // never answers
    "/get/html": (response) => response.end("<html>not json</html>"),
    "/get/broken": (response) => response.writeHead(503).end("try later"),
    "/get/refused": (response) => response.writeHead(400).end('{"error":"value_too_large"}'),
  };
  const server = createServer((request, response) => replies[request.url](response)).listen(0, "127.0.0.1");
  await once(server, "listening");
  t.after(() => (server.closeAllConnections(), server.close()));
  const stub = new TagCache({ url: `http://127.0.0.1:${server.address().port}`, timeout: 0.1 });

  await assert.rejects(stub.get("slow"), (error) => error instanceof ConnectionError && /timed out/.test(error.message));
  await assert.rejects(stub.get("html"), ConnectionError);
  await assert.rejects(stub.get("broken"), (error) => error instanceof ServerError && error.status === 503);
  await assert.rejects(stub.get("refused"), (error) => error instanceof InvalidRequestError && error.code === "value_too_large");
});

test("17 key too long", async () => {
  await assert.rejects(
    cache.set(P + "k".repeat(1025), "x"),
    (error) => error instanceof InvalidRequestError && error.code === "key_too_long",
  );
});

test("18 token", async () => {
  const login = await fetch(URL + "/auth/login", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ username: USERNAME, password: PASSWORD }),
  });
  const { token } = await login.json();
  const withToken = new TagCache({ url: URL, token });
  await withToken.set(P + "tok", "x");
  assert.equal(await withToken.get(P + "tok"), "x");
});

test("19 trailing slash in the url is ignored and the client is shareable", async () => {
  const slashed = new TagCache({ url: URL + "/", username: USERNAME, password: PASSWORD });
  await Promise.all(Array.from({ length: 20 }, (_, i) => slashed.set(P + "p" + i, String(i))));
  const found = await slashed.getMany(Array.from({ length: 20 }, (_, i) => P + "p" + i));
  assert.equal(found.size, 20);
  assert.equal(found.get(P + "p7"), "7");
});
