package io.github.aminshamim.tagcache.kotlin

import kotlin.time.Duration
import kotlin.time.Duration.Companion.milliseconds

/** A stored key with its metadata. */
data class Entry(
    val key: String,
    /** The stored value; `null` in [TagCache.search] results. */
    val value: String?,
    val tags: List<String>,
    /** Milliseconds until the key expires; `null` means it never does. */
    val ttlMs: Long?,
    /** When the key was written, as Unix time in milliseconds. */
    val createdMs: Long?,
) {
    /** [ttlMs] as a [Duration]; `null` means the key never expires. */
    val ttl: Duration? get() = ttlMs?.milliseconds
}

/** Server counters. Fields an older server does not report are zero / empty. */
data class Stats(
    val hits: Long,
    val misses: Long,
    val puts: Long,
    val invalidations: Long,
    val items: Long,
    val bytes: Long,
    val tags: Long,
    val evictions: Long,
    val usedMemory: Long,
    /** `0` means unlimited. */
    val maxMemory: Long,
    val hitRatio: Double,
    val evictionPolicy: String,
)

/** Which keys [TagCache.invalidateTags] removes: `TagMatch.ANY` or `TagMatch.ALL`. */
typealias TagMatch = io.github.aminshamim.tagcache.TagMatch

// The exceptions are the Java client's own, so code that mixes both clients catches one set of types.

/** Base class for every error this library raises. A missing key is never an error. */
typealias TagCacheException = io.github.aminshamim.tagcache.TagCacheException

/** The server rejected the credentials (HTTP 401). */
typealias UnauthorizedException = io.github.aminshamim.tagcache.UnauthorizedException

/** The server refused the request; `code` says why, e.g. `key_too_long`. */
typealias InvalidRequestException = io.github.aminshamim.tagcache.InvalidRequestException

/** The server answered with an unexpected HTTP `status`. */
typealias ServerException = io.github.aminshamim.tagcache.ServerException

/** Could not reach the server, the request timed out, or the reply was not the expected JSON. */
typealias ConnectionException = io.github.aminshamim.tagcache.ConnectionException
