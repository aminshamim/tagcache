import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif

/// A client for one TagCache server. Safe to share between tasks; connections are reused.
///
/// `@unchecked` only because older Linux toolchains do not mark the thread-safe `URLSession` as Sendable.
public struct TagCache: @unchecked Sendable {
    /// Which keys `invalidateTags` removes: those with at least one of the tags, or with every tag.
    public enum Mode: String, Sendable {
        case any, all
    }

    private let base: String
    private let authorization: String?
    private let session: URLSession

    /// - Parameters:
    ///   - url: base URL of the server; a trailing `/` is ignored.
    ///   - username: with `password`, sent as HTTP Basic auth.
    ///   - token: sent as a bearer token instead of Basic auth when given.
    ///   - timeout: seconds allowed per request (connect and read).
    public init(
        url: URL = URL(string: "http://127.0.0.1:8888")!,
        username: String? = nil,
        password: String? = nil,
        token: String? = nil,
        timeout: TimeInterval = 5
    ) {
        var base = url.absoluteString
        while base.hasSuffix("/") { base.removeLast() }
        self.base = base
        if let token {
            authorization = "Bearer \(token)"
        } else if let username, let password {
            authorization = "Basic " + Data("\(username):\(password)".utf8).base64EncodedString()
        } else {
            authorization = nil
        }
        let configuration = URLSessionConfiguration.ephemeral
        configuration.timeoutIntervalForRequest = timeout
        configuration.timeoutIntervalForResource = timeout
        configuration.urlCache = nil
        session = URLSession(configuration: configuration)
    }

    // MARK: Writing

    /// Stores `value` under `key`, replacing what was there. `ttl` is in seconds.
    public func set(_ key: String, _ value: String, tags: [String] = [], ttl: TimeInterval? = nil) async throws {
        _ = try await post("/put", ["key": checked(key), "value": value, "tags": tags, "ttl_ms": milliseconds(ttl)])
    }

    /// Stores `value` only if `key` does not exist. True if it was stored.
    public func add(_ key: String, _ value: String, tags: [String] = [], ttl: TimeInterval? = nil) async throws -> Bool {
        let body: [String: Any?] = ["key": try checked(key), "value": value, "tags": tags, "ttl_ms": try milliseconds(ttl)]
        return try decode(Added.self, await post("/add", body)).added ?? false
    }

    /// Adds `by` to a counter (created at `by` if missing) and returns the new value.
    /// `tags` and `ttl`, when given, replace the key's tags and lifetime.
    public func increment(_ key: String, by: Int = 1, tags: [String]? = nil, ttl: TimeInterval? = nil) async throws -> Int {
        try await count("/incr", key, by, tags, ttl)
    }

    /// Subtracts `by` from a counter and returns the new value.
    public func decrement(_ key: String, by: Int = 1, tags: [String]? = nil, ttl: TimeInterval? = nil) async throws -> Int {
        try await count("/decr", key, by, tags, ttl)
    }

    // MARK: Reading

    /// The value stored under `key`, or nil.
    public func get(_ key: String) async throws -> String? {
        try decode(Value<String>.self, await request("GET", "/get/" + segment(checked(key)))).value
    }

    /// The value with its tags, remaining lifetime and creation time, or nil.
    public func getEntry(_ key: String) async throws -> Entry? {
        let data = try await request("GET", "/keys/" + segment(checked(key)) + "?raw=true")
        return try decode(Outcome.self, data).error == "not_found" ? nil : try decode(Entry.self, data)
    }

    /// Values for the keys that exist; missing keys are left out.
    public func getMany(_ keys: [String]) async throws -> [String: String] {
        let items = try decode(Items.self, await post("/keys/bulk/get", ["keys": keys, "raw": true])).items ?? []
        return Dictionary(items.map { ($0.key, $0.value ?? "") }, uniquingKeysWith: { $1 })
    }

    /// Names of the keys carrying `tag`.
    public func keysByTag(_ tag: String, limit: Int? = nil) async throws -> [String] {
        let query = "tag=" + segment(tag) + (limit.map { "&limit=\($0)" } ?? "")
        return try decode(Keys<String>.self, await request("GET", "/keys-by-tag?" + query)).keys ?? []
    }

    /// Finds keys by tags, key prefix or glob pattern. Entries come back without values.
    public func search(
        tagAny: [String]? = nil,
        tagAll: [String]? = nil,
        prefix: String? = nil,
        pattern: String? = nil,
        limit: Int? = nil
    ) async throws -> [Entry] {
        let body: [String: Any?] = ["tag_any": tagAny, "tag_all": tagAll, "q": prefix, "pattern": pattern, "limit": limit]
        return try decode(Keys<Entry>.self, await post("/search", body)).keys ?? []
    }

    // MARK: Removing

    /// Removes one key. True if it existed.
    public func delete(_ key: String) async throws -> Bool {
        try decode(Success.self, await post("/invalidate-key", ["key": checked(key)])).success ?? false
    }

    /// Removes several keys. Returns how many existed.
    public func deleteMany(_ keys: [String]) async throws -> Int {
        try decode(Count.self, await post("/invalidate/keys", ["keys": keys])).count ?? 0
    }

    /// Removes every key carrying `tag`. Returns how many were removed.
    public func invalidateTag(_ tag: String) async throws -> Int {
        try decode(Count.self, await post("/invalidate-tag", ["tag": tag])).count ?? 0
    }

    /// Removes keys carrying any of `tags` (`.any`) or all of them (`.all`).
    public func invalidateTags(_ tags: [String], mode: Mode = .any) async throws -> Int {
        try decode(Count.self, await post("/invalidate/tags", ["tags": tags, "mode": mode.rawValue])).count ?? 0
    }

    /// Removes everything. Returns how many keys were removed.
    public func flush() async throws -> Int {
        try decode(Count.self, await request("POST", "/flush")).count ?? 0
    }

    // MARK: Server

    /// Hit/miss counters, item count and memory figures.
    public func stats() async throws -> Stats {
        try decode(Stats.self, await request("GET", "/stats"))
    }

    /// True if the server is up. Never throws: an unreachable server is `false`.
    public func health() async -> Bool {
        (try? decode(Health.self, await request("GET", "/health")).status) == "ok"
    }

    // MARK: Plumbing

    private func count(_ path: String, _ key: String, _ by: Int, _ tags: [String]?, _ ttl: TimeInterval?) async throws -> Int {
        let body: [String: Any?] = ["key": try checked(key), "by": by, "tags": tags, "ttl_ms": try milliseconds(ttl)]
        guard let value = try decode(Value<Int>.self, await post(path, body)).value else {
            throw TagCacheError.connection("no value in the reply from \(path)")
        }
        return value
    }

    /// Sends `body` as JSON, leaving out the fields that are nil.
    private func post(_ path: String, _ body: [String: Any?]) async throws -> Data {
        try await request("POST", path, body: JSONSerialization.data(withJSONObject: body.compactMapValues { $0 }))
    }

    /// Performs the request and returns the body of a successful reply, which is always a JSON object.
    private func request(_ method: String, _ path: String, body: Data? = nil) async throws -> Data {
        guard let url = URL(string: base + path) else {
            throw TagCacheError.connection("invalid URL: \(base + path)")
        }
        var request = URLRequest(url: url)
        request.httpMethod = method
        request.httpBody = body
        request.setValue("application/json", forHTTPHeaderField: "Accept")
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        if let authorization {
            request.setValue(authorization, forHTTPHeaderField: "Authorization")
        }

        var data: Data
        let status: Int
        do {
            let (received, response) = try await send(request)
            data = received
            status = (response as? HTTPURLResponse)?.statusCode ?? 0
        } catch {
            throw TagCacheError.connection("cannot reach TagCache at \(base): \(error.localizedDescription)")
        }
        if status == 401 {
            throw TagCacheError.unauthorized
        }
        if data.isEmpty {
            data = Data("{}".utf8)
        }
        let succeeded = (200..<300).contains(status)
        let text = String(decoding: data, as: UTF8.self)
        guard let reply = try? JSONDecoder().decode(Outcome.self, from: data) else {
            throw succeeded
                ? TagCacheError.connection("expected a JSON object from \(path), got: \(text.prefix(200))")
                : TagCacheError.server(status: status, body: text)
        }
        if status == 400 || (succeeded && reply.ok == false) {
            throw TagCacheError.invalidRequest(code: reply.error ?? "invalid_request")
        }
        guard succeeded else {
            throw TagCacheError.server(status: status, body: text)
        }
        return data
    }

    private func send(_ request: URLRequest) async throws -> (Data, URLResponse) {
        #if compiler(>=6.0) || !canImport(FoundationNetworking)
        return try await session.data(for: request)
        #else
        // Linux before Swift 6 has no async URLSession API. This fallback does not forward task cancellation.
        return try await withCheckedThrowingContinuation { continuation in
            session.dataTask(with: request) { data, response, error in
                if let response {
                    continuation.resume(returning: (data ?? Data(), response))
                } else {
                    continuation.resume(throwing: error ?? URLError(.unknown))
                }
            }.resume()
        }
        #endif
    }
}

// MARK: - Helpers

// The shapes of the server's replies. Every field is optional so a surprising reply never crashes.
private struct Outcome: Decodable { var ok: Bool?; var error: String? }
private struct Value<T: Decodable>: Decodable { var value: T? }
private struct Keys<T: Decodable>: Decodable { var keys: [T]? }
private struct Items: Decodable { var items: [Entry]? }
private struct Added: Decodable { var added: Bool? }
private struct Success: Decodable { var success: Bool? }
private struct Count: Decodable { var count: Int? }
private struct Health: Decodable { var status: String? }

private func decode<T: Decodable>(_ type: T.Type, _ data: Data) throws -> T {
    do {
        return try JSONDecoder().decode(type, from: data)
    } catch {
        throw TagCacheError.connection("unexpected reply: \(String(decoding: data, as: UTF8.self).prefix(200))")
    }
}

/// An empty key would turn `/get/{key}` into a different route, so it is refused here.
private func checked(_ key: String) throws -> String {
    guard !key.isEmpty else { throw TagCacheError.invalidRequest(code: "empty_key") }
    return key
}

private let unreserved = CharacterSet(charactersIn: "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~")

/// `text` percent-encoded as a single URL path segment (or query value).
private func segment(_ text: String) -> String {
    text.addingPercentEncoding(withAllowedCharacters: unreserved) ?? text
}

/// Seconds as the integer `ttl_ms` the server expects: rounded up, at least 1.
private func milliseconds(_ ttl: TimeInterval?) throws -> Int? {
    guard let ttl else { return nil }
    guard let rounded = Int(exactly: (ttl * 1000).rounded(.up)) else {
        throw TagCacheError.invalidRequest(code: "invalid_ttl")
    }
    return max(1, rounded)
}
