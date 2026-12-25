/// A stored key with its metadata. `value` is nil in search results.
public struct Entry: Decodable, Sendable, Equatable {
    public let key: String
    public let value: String?
    public let tags: [String]
    /// Milliseconds remaining; nil = never expires.
    public let ttlMs: Int?
    /// Creation time as Unix milliseconds.
    public let createdMs: Int?

    private enum CodingKeys: String, CodingKey {
        case key, value, tags
        case ttlMs = "ttl_ms"
        case createdMs = "created_ms"
    }

    public init(from decoder: Decoder) throws {
        let json = try decoder.container(keyedBy: CodingKeys.self)
        key = try json.decode(String.self, forKey: .key)
        value = try json.decodeIfPresent(String.self, forKey: .value)
        tags = try json.decodeIfPresent([String].self, forKey: .tags) ?? []
        ttlMs = try json.decodeIfPresent(Int.self, forKey: .ttlMs)
        createdMs = try json.decodeIfPresent(Int.self, forKey: .createdMs)
    }
}

/// Server counters. Fields an older server does not report stay at zero / empty.
public struct Stats: Decodable, Sendable, Equatable {
    public let hits: Int
    public let misses: Int
    public let puts: Int
    public let invalidations: Int
    public let items: Int
    public let bytes: Int
    public let tags: Int
    public let evictions: Int
    public let usedMemory: Int
    public let maxMemory: Int
    public let hitRatio: Double
    public let evictionPolicy: String

    private enum CodingKeys: String, CodingKey {
        case hits, misses, puts, invalidations, items, bytes, tags, evictions
        case usedMemory = "used_memory"
        case maxMemory = "max_memory"
        case hitRatio = "hit_ratio"
        case evictionPolicy = "eviction_policy"
    }

    public init(from decoder: Decoder) throws {
        let json = try decoder.container(keyedBy: CodingKeys.self)
        func int(_ key: CodingKeys) throws -> Int { try json.decodeIfPresent(Int.self, forKey: key) ?? 0 }
        hits = try int(.hits)
        misses = try int(.misses)
        puts = try int(.puts)
        invalidations = try int(.invalidations)
        items = try int(.items)
        bytes = try int(.bytes)
        tags = try int(.tags)
        evictions = try int(.evictions)
        usedMemory = try int(.usedMemory)
        maxMemory = try int(.maxMemory)
        hitRatio = try json.decodeIfPresent(Double.self, forKey: .hitRatio) ?? 0
        evictionPolicy = try json.decodeIfPresent(String.self, forKey: .evictionPolicy) ?? ""
    }
}
