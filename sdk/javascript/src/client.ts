import { ConnectionError, InvalidRequestError, ServerError, TagCacheError, UnauthorizedError } from "./errors.js";
import type { CounterOptions, Entry, SearchOptions, Stats, TagCacheOptions, WriteOptions } from "./types.js";

/** A JSON object as the server sends it. */
type Json = Record<string, any>;

/**
 * A client for one TagCache server.
 *
 * Holds no state besides its settings, so one instance can be shared freely;
 * connections are pooled and reused by the runtime's `fetch`.
 */
export class TagCache {
  readonly #base: string;
  readonly #headers: Record<string, string> = { Accept: "application/json", "Content-Type": "application/json" };
  readonly #timeoutMs: number;

  constructor({ url = "http://127.0.0.1:8888", username, password, token, timeout = 5 }: TagCacheOptions = {}) {
    if (!/^https?:\/\/[^/]/.test(url)) {
      throw new TypeError(`url must look like http://host:port, got ${JSON.stringify(url)}`);
    }
    this.#base = url.replace(/\/+$/, "");
    this.#timeoutMs = toMs(timeout);
    if (token) {
      this.#headers.Authorization = `Bearer ${token}`;
    } else if (username !== undefined && password !== undefined) {
      const bytes = new TextEncoder().encode(`${username}:${password}`);
      this.#headers.Authorization = `Basic ${btoa(String.fromCharCode(...bytes))}`;
    }
  }

  // ---- writing ---------------------------------------------------------------------------

  /** Store `value` under `key`, replacing what was there. */
  async set(key: string, value: string, options: WriteOptions = {}): Promise<void> {
    await this.#post("/put", writeBody(key, value, options));
  }

  /** Store `value` only if `key` does not exist. Resolves to `true` if it was stored. */
  async add(key: string, value: string, options: WriteOptions = {}): Promise<boolean> {
    return Boolean((await this.#post("/add", writeBody(key, value, options))).added);
  }

  /** Add `by` to a counter (created at `by` if missing) and return the new value. */
  increment(key: string, by = 1, options: CounterOptions = {}): Promise<number> {
    return this.#count("/incr", key, by, options);
  }

  /** Subtract `by` from a counter and return the new value. */
  decrement(key: string, by = 1, options: CounterOptions = {}): Promise<number> {
    return this.#count("/decr", key, by, options);
  }

  // ---- reading ---------------------------------------------------------------------------

  /** The value stored under `key`, or `null`. */
  async get(key: string): Promise<string | null> {
    return (await this.#request("GET", `/get/${segment(key)}`)).value ?? null;
  }

  /** The value with its tags, remaining lifetime and creation time, or `null`. */
  async getEntry(key: string): Promise<Entry | null> {
    const data = await this.#request("GET", `/keys/${segment(key)}?raw=true`);
    return data.error === "not_found" ? null : toEntry(data);
  }

  /** Values for the keys that exist, as a `Map` of key to value; missing keys are left out. */
  async getMany(keys: Iterable<string>): Promise<Map<string, string>> {
    const data = await this.#post("/keys/bulk/get", { keys: [...keys], raw: true });
    return new Map((data.items ?? []).map((item: Json) => [item.key, item.value]));
  }

  /** Names of the keys carrying `tag`, at most `limit` of them when given. */
  async keysByTag(tag: string, limit?: number): Promise<string[]> {
    const query = new URLSearchParams(limit === undefined ? { tag } : { tag, limit: String(limit) });
    return (await this.#request("GET", `/keys-by-tag?${query}`)).keys ?? [];
  }

  /** Find keys by tags, key prefix or glob pattern. Entries come back without values. */
  async search({ tagAny, tagAll, prefix, pattern, limit }: SearchOptions = {}): Promise<Entry[]> {
    // JSON.stringify drops the fields left undefined.
    const data = await this.#post("/search", { tag_any: tagAny, tag_all: tagAll, q: prefix, pattern, limit });
    return (data.keys ?? []).map(toEntry);
  }

  // ---- removing --------------------------------------------------------------------------

  /** Remove one key. Resolves to `true` if it existed. */
  async delete(key: string): Promise<boolean> {
    checkKey(key);
    return Boolean((await this.#post("/invalidate-key", { key })).success);
  }

  /** Remove several keys. Resolves to how many existed. */
  async deleteMany(keys: Iterable<string>): Promise<number> {
    return Number((await this.#post("/invalidate/keys", { keys: [...keys] })).count ?? 0);
  }

  /** Remove every key carrying `tag`. Resolves to how many were removed. */
  async invalidateTag(tag: string): Promise<number> {
    return Number((await this.#post("/invalidate-tag", { tag })).count ?? 0);
  }

  /** Remove keys carrying any of `tags` (`"any"`, the default) or all of them (`"all"`). */
  async invalidateTags(tags: Iterable<string>, mode: "any" | "all" = "any"): Promise<number> {
    if (mode !== "any" && mode !== "all") throw new TypeError('mode must be "any" or "all"');
    return Number((await this.#post("/invalidate/tags", { tags: [...tags], mode })).count ?? 0);
  }

  /** Remove everything. Resolves to how many keys were removed. */
  async flush(): Promise<number> {
    return Number((await this.#post("/flush")).count ?? 0);
  }

  // ---- server ----------------------------------------------------------------------------

  /** Hit/miss counters, item count and memory figures. */
  async stats(): Promise<Stats> {
    const data = await this.#request("GET", "/stats");
    return {
      hits: data.hits ?? 0,
      misses: data.misses ?? 0,
      puts: data.puts ?? 0,
      invalidations: data.invalidations ?? 0,
      items: data.items ?? 0,
      bytes: data.bytes ?? 0,
      tags: data.tags ?? 0,
      evictions: data.evictions ?? 0,
      usedMemory: data.used_memory ?? 0,
      maxMemory: data.max_memory ?? 0,
      hitRatio: data.hit_ratio ?? 0,
      evictionPolicy: data.eviction_policy ?? "",
    };
  }

  /** `true` if the server is up. Never rejects for an unreachable server. */
  async health(): Promise<boolean> {
    try {
      return (await this.#request("GET", "/health")).status === "ok";
    } catch (error) {
      if (error instanceof TagCacheError) return false;
      throw error;
    }
  }

  // ---- plumbing --------------------------------------------------------------------------

  async #count(path: string, key: string, by: number, { tags, ttl }: CounterOptions): Promise<number> {
    checkKey(key);
    // Counters travel as JSON numbers, so values beyond Number.MAX_SAFE_INTEGER lose precision.
    const data = await this.#post(path, { key, by, tags, ttl_ms: ttl === undefined ? undefined : toMs(ttl) });
    return Number(data.value);
  }

  #post(path: string, body?: Json): Promise<Json> {
    return this.#request("POST", path, body);
  }

  async #request(method: string, path: string, body?: Json): Promise<Json> {
    let status: number;
    let text: string;
    try {
      const response = await fetch(this.#base + path, {
        method,
        headers: this.#headers,
        body: body === undefined ? undefined : JSON.stringify(body),
        signal: AbortSignal.timeout(this.#timeoutMs),
      });
      status = response.status;
      text = await response.text();
    } catch (error) {
      const reason = error instanceof Error && error.name === "TimeoutError" ? "timed out" : describe(error);
      throw new ConnectionError(`cannot reach TagCache at ${this.#base}: ${reason}`, { cause: error });
    }
    const ok = status >= 200 && status < 300;
    if (status === 401) throw new UnauthorizedError("the server rejected the credentials");
    let data: unknown;
    try {
      data = text ? JSON.parse(text) : {};
    } catch {
      data = undefined;
    }
    if (typeof data !== "object" || data === null || Array.isArray(data)) {
      if (ok) throw new ConnectionError(`expected a JSON object from ${path}, got: ${text.slice(0, 200)}`);
      throw new ServerError(status, text);
    }
    const json = data as Json;
    if (status === 400 || (ok && json.ok === false)) {
      throw new InvalidRequestError(String(json.error || "invalid_request"));
    }
    if (!ok) throw new ServerError(status, text);
    return json;
  }
}

function checkKey(key: string): void {
  if (!key) throw new InvalidRequestError("empty_key");
}

/** `key` percent-encoded as a single URL path segment. */
function segment(key: string): string {
  checkKey(key);
  return encodeURIComponent(key);
}

/** Seconds as whole milliseconds, rounded up to at least 1. */
function toMs(seconds: number): number {
  return Math.max(1, Math.ceil(seconds * 1000));
}

function writeBody(key: string, value: string, { tags = [], ttl }: WriteOptions): Json {
  checkKey(key);
  if (typeof value !== "string") {
    throw new TypeError(`value must be a string, got ${typeof value}; serialise it first (e.g. JSON.stringify)`);
  }
  return { key, value, tags: [...tags], ttl_ms: ttl === undefined ? undefined : toMs(ttl) };
}

function toEntry(data: Json): Entry {
  return {
    key: data.key,
    value: data.value ?? null,
    tags: data.tags ?? [],
    ttlMs: data.ttl_ms ?? null,
    createdMs: data.created_ms ?? null,
  };
}

/** The message of a fetch failure, including the underlying cause (e.g. ECONNREFUSED) when there is one. */
function describe(error: unknown): string {
  if (!(error instanceof Error)) return String(error);
  return error.cause instanceof Error ? `${error.message}: ${error.cause.message}` : error.message;
}
