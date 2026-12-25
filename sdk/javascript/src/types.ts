/** Options for `new TagCache(options)`. */
export interface TagCacheOptions {
  /** Base URL of the server. Default `http://127.0.0.1:8888`. A trailing `/` is ignored. */
  url?: string;
  /** With `password`, sent as HTTP Basic auth. */
  username?: string;
  password?: string;
  /** Sent as a bearer token instead of Basic auth when given. */
  token?: string;
  /** Seconds allowed per request. Default 5. */
  timeout?: number;
}

/** Optional arguments of `set` and `add`. */
export interface WriteOptions {
  /** Tags to attach. Omitted means no tags. */
  tags?: readonly string[];
  /** Lifetime in seconds (fractions allowed). Omitted means the server default (normally: never expires). */
  ttl?: number;
}

/** Optional arguments of `increment` and `decrement`. When given, they replace the key's tags and lifetime. */
export type CounterOptions = WriteOptions;

/** Arguments of `search`. Every field is optional; the ones given must all match. */
export interface SearchOptions {
  /** Keys carrying at least one of these tags. */
  tagAny?: readonly string[];
  /** Keys carrying every one of these tags. */
  tagAll?: readonly string[];
  /** Keys starting with this text. */
  prefix?: string;
  /** Keys matching this glob pattern (`*`, `?`). */
  pattern?: string;
  /** At most this many results. */
  limit?: number;
}

/** A stored key with its metadata. */
export interface Entry {
  key: string;
  /** `null` in `search` results. */
  value: string | null;
  tags: string[];
  /** Milliseconds remaining; `null` = never expires. */
  ttlMs: number | null;
  /** Unix time in milliseconds when the key was written; may be `null`. */
  createdMs: number | null;
}

/** Server counters. Fields an older server does not report are zero / empty. */
export interface Stats {
  hits: number;
  misses: number;
  puts: number;
  invalidations: number;
  items: number;
  bytes: number;
  tags: number;
  evictions: number;
  usedMemory: number;
  maxMemory: number;
  hitRatio: number;
  evictionPolicy: string;
}
