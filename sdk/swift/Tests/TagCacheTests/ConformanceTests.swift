// Conformance tests (sdk/README.md checklist). They need a running server; see README.
import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
import TagCache
import XCTest

private let environment = ProcessInfo.processInfo.environment
private let url = URL(string: environment["TAGCACHE_URL"] ?? "http://127.0.0.1:8888")!
private let username = environment["TAGCACHE_USERNAME"] ?? "admin"
private let password = environment["TAGCACHE_PASSWORD"] ?? "password"
private let p = "sdktest:swift:"  // every key and tag these tests touch starts with this
private let unreachable = URL(string: "http://127.0.0.1:1")!

final class ConformanceTests: XCTestCase {
    private let cache = TagCache(url: url, username: username, password: password)

    override func setUp() async throws { try await removeTestKeys() }
    override func tearDown() async throws { try await removeTestKeys() }

    private func removeTestKeys() async throws {
        _ = try await cache.deleteMany(try await cache.search(prefix: p, limit: 10_000).map(\.key))
    }

    /// Runs `body` and returns the `TagCacheError` it throws, failing the test if it throws nothing else.
    private func thrown<T>(_ body: () async throws -> T, line: UInt = #line) async -> TagCacheError? {
        do {
            _ = try await body()
            XCTFail("expected an error", line: line)
        } catch let error as TagCacheError {
            return error
        } catch {
            XCTFail("expected a TagCacheError, got \(error)", line: line)
        }
        return nil
    }

    func test01ValuesAreReturnedUnchanged() async throws {
        for value in ["hello", "42", #"{"a":1}"#, "", "línea\n2"] {
            try await cache.set(p + "v", value)
            let stored = try await cache.get(p + "v")
            XCTAssertEqual(stored, value)
        }
    }

    func test02MissingKey() async throws {
        let value = try await cache.get(p + "missing")
        XCTAssertNil(value)
        let deleted = try await cache.delete(p + "missing")
        XCTAssertFalse(deleted)
    }

    func test03AwkwardKey() async throws {
        let key = p + "a/b c?d#e=ü%41&f+g"
        try await cache.set(key, "x", tags: [p + "awkward"])
        var value = try await cache.get(key)
        XCTAssertEqual(value, "x")
        let entry = try await cache.getEntry(key)
        XCTAssertEqual(entry?.key, key)
        let deleted = try await cache.delete(key)
        XCTAssertTrue(deleted)
        value = try await cache.get(key)
        XCTAssertNil(value)
    }

    func test04Add() async throws {
        let first = try await cache.add(p + "once", "first")
        let second = try await cache.add(p + "once", "second")
        let value = try await cache.get(p + "once")
        XCTAssertTrue(first)
        XCTAssertFalse(second)
        XCTAssertEqual(value, "first")
    }

    func test05Counters() async throws {
        let one = try await cache.increment(p + "n")
        let eleven = try await cache.increment(p + "n", by: 10)
        let seven = try await cache.decrement(p + "n", by: 4)
        XCTAssertEqual([one, eleven, seven], [1, 11, 7])
        try await cache.set(p + "word", "abc")
        let error = await thrown { try await cache.increment(p + "word") }
        guard case .invalidRequest = error else { return XCTFail("expected invalidRequest, got \(String(describing: error))") }
    }

    func test06TTL() async throws {
        try await cache.set(p + "ttl", "x", ttl: 60)
        let remaining = try await cache.getEntry(p + "ttl")?.ttlMs ?? 0
        XCTAssertTrue(0 < remaining && remaining <= 60_000, "\(remaining)")
        try await cache.set(p + "forever", "x")
        let forever = try await cache.getEntry(p + "forever")
        XCTAssertNotNil(forever)
        XCTAssertNil(forever?.ttlMs)
        try await cache.set(p + "brief", "x", ttl: 0.05)
        try await Task.sleep(nanoseconds: 200_000_000)
        let brief = try await cache.get(p + "brief")
        XCTAssertNil(brief)
        let error = await thrown { try await cache.set(p + "never", "x", ttl: .infinity) }
        XCTAssertEqual(error, .invalidRequest(code: "invalid_ttl"))
    }

    func test07GetEntry() async throws {
        try await cache.set(p + "e", "42", tags: [p + "t1", p + "t2"])
        let entry = try await cache.getEntry(p + "e")
        XCTAssertEqual(entry?.key, p + "e")
        XCTAssertEqual(entry?.value, "42")
        XCTAssertEqual(entry?.tags.sorted(), [p + "t1", p + "t2"])
        XCTAssertGreaterThan(entry?.createdMs ?? 0, 0)
        let missing = try await cache.getEntry(p + "missing")
        XCTAssertNil(missing)
    }

    func test08GetMany() async throws {
        try await cache.set(p + "m1", "1")
        try await cache.set(p + "m2", #"{"b":2}"#)
        let found = try await cache.getMany([p + "m1", p + "m2", p + "missing"])
        XCTAssertEqual(found, [p + "m1": "1", p + "m2": #"{"b":2}"#])
    }

    func test09DeleteMany() async throws {
        try await cache.set(p + "d1", "x")
        try await cache.set(p + "d2", "x")
        let removed = try await cache.deleteMany([p + "d1", p + "d2", p + "missing"])
        XCTAssertEqual(removed, 2)
    }

    func test10InvalidateTag() async throws {
        try await cache.set(p + "a", "x", tags: [p + "red"])
        try await cache.set(p + "b", "x", tags: [p + "red", p + "blue"])
        try await cache.set(p + "c", "x", tags: [p + "blue"])
        let removed = try await cache.invalidateTag(p + "red")
        XCTAssertEqual(removed, 2)
        let left = try await cache.getMany([p + "a", p + "b", p + "c"])
        XCTAssertEqual(left, [p + "c": "x"])
    }

    func test11InvalidateTags() async throws {
        func fill() async throws {
            try await cache.set(p + "a", "x", tags: [p + "red"])
            try await cache.set(p + "b", "x", tags: [p + "red", p + "blue"])
            try await cache.set(p + "c", "x", tags: [p + "green"])
        }
        try await fill()
        var removed = try await cache.invalidateTags([p + "red", p + "blue"], mode: .all)
        XCTAssertEqual(removed, 1)
        var left = try await cache.getMany([p + "a", p + "b", p + "c"])
        XCTAssertEqual(left.keys.sorted(), [p + "a", p + "c"])
        try await fill()
        removed = try await cache.invalidateTags([p + "red", p + "blue"])
        XCTAssertEqual(removed, 2)
        left = try await cache.getMany([p + "a", p + "b", p + "c"])
        XCTAssertEqual(left.keys.sorted(), [p + "c"])
    }

    func test12KeysByTag() async throws {
        for name in ["a", "b", "c"] {
            try await cache.set(p + name, "x", tags: [p + "group"])
        }
        let all = try await cache.keysByTag(p + "group")
        XCTAssertEqual(all.sorted(), [p + "a", p + "b", p + "c"])
        let two = try await cache.keysByTag(p + "group", limit: 2)
        XCTAssertEqual(two.count, 2)
    }

    func test13Search() async throws {
        try await cache.set(p + "s:1", "x", tags: [p + "red"])
        try await cache.set(p + "s:2", "x", tags: [p + "red", p + "blue"])
        try await cache.set(p + "other", "x", tags: [p + "blue"])
        let byAny = try await cache.search(tagAny: [p + "red", p + "blue"])
        XCTAssertEqual(byAny.map(\.key).sorted(), [p + "other", p + "s:1", p + "s:2"])
        let byAll = try await cache.search(tagAll: [p + "red", p + "blue"])
        XCTAssertEqual(byAll.map(\.key), [p + "s:2"])
        XCTAssertNil(byAll.first?.value)
        XCTAssertEqual(byAll.first?.tags.sorted(), [p + "blue", p + "red"])
        let byPrefix = try await cache.search(prefix: p + "s:")
        XCTAssertEqual(byPrefix.map(\.key).sorted(), [p + "s:1", p + "s:2"])
        let byPattern = try await cache.search(pattern: p + "s:?")
        XCTAssertEqual(byPattern.map(\.key).sorted(), [p + "s:1", p + "s:2"])
        let limited = try await cache.search(prefix: p, limit: 1)
        XCTAssertEqual(limited.count, 1)
    }

    func test14Stats() async throws {
        try await cache.set(p + "counted", "x")
        let stats = try await cache.stats()
        XCTAssertGreaterThanOrEqual(stats.items, 1)
        XCTAssertGreaterThanOrEqual(stats.puts, 1)
        XCTAssertTrue((0.0...1.0).contains(stats.hitRatio))
        XCTAssertFalse(stats.evictionPolicy.isEmpty)
    }

    func test15Health() async {
        let up = await cache.health()
        XCTAssertTrue(up)
        let down = await TagCache(url: unreachable, timeout: 1).health()
        XCTAssertFalse(down)
    }

    func test16Errors() async {
        let wrongPassword = TagCache(url: url, username: username, password: "wrong-" + password)
        var error = await thrown { try await wrongPassword.get(p + "x") }
        XCTAssertEqual(error, .unauthorized)
        error = await thrown { try await TagCache(url: unreachable, timeout: 1).get(p + "x") }
        guard case .connection = error else { return XCTFail("expected connection, got \(String(describing: error))") }
        error = await thrown { try await cache.get("") }
        XCTAssertEqual(error, .invalidRequest(code: "empty_key"))
    }

    func test17KeyTooLong() async {
        let error = await thrown { try await cache.set(p + String(repeating: "k", count: 1025), "x") }
        XCTAssertEqual(error, .invalidRequest(code: "key_too_long"))
    }

    func test18Token() async throws {
        var login = URLRequest(url: url.appendingPathComponent("auth/login"))
        login.httpMethod = "POST"
        login.setValue("application/json", forHTTPHeaderField: "Content-Type")
        login.httpBody = try JSONEncoder().encode(["username": username, "password": password])
        let data: Data = try await withCheckedThrowingContinuation { continuation in
            URLSession.shared.dataTask(with: login) { data, _, error in
                continuation.resume(with: data.map(Result.success) ?? .failure(error ?? URLError(.unknown)))
            }.resume()
        }
        let token = try XCTUnwrap(try JSONDecoder().decode([String: AnyDecodable].self, from: data)["token"]?.string)
        let withToken = TagCache(url: url, token: token)
        try await withToken.set(p + "tok", "x")
        let value = try await withToken.get(p + "tok")
        XCTAssertEqual(value, "x")
    }

    func test19TrailingSlashInURLIsIgnored() async throws {
        let withSlash = TagCache(url: URL(string: url.absoluteString + "/")!, username: username, password: password)
        try await withSlash.set(p + "slash", "x")
        let value = try await withSlash.get(p + "slash")
        XCTAssertEqual(value, "x")
    }

    func test20ModelsTolerateMissingAndUnknownFields() throws {
        let stats = try JSONDecoder().decode(Stats.self, from: Data(#"{"hits":3,"hit_ratio":0.5,"shard_count":16}"#.utf8))
        XCTAssertEqual([stats.hits, stats.misses, stats.usedMemory], [3, 0, 0])
        XCTAssertEqual(stats.hitRatio, 0.5)
        XCTAssertEqual(stats.evictionPolicy, "")
        let entry = try JSONDecoder().decode(Entry.self, from: Data(#"{"key":"k","ttl_ms":null,"new":1}"#.utf8))
        XCTAssertEqual(entry.key, "k")
        XCTAssertEqual(entry.tags, [])
        XCTAssertNil(entry.value)
        XCTAssertNil(entry.ttlMs)
    }
}

/// The login reply mixes strings and numbers; only the strings matter here.
private struct AnyDecodable: Decodable {
    let string: String?
    init(from decoder: Decoder) throws {
        string = try? decoder.singleValueContainer().decode(String.self)
    }
}
