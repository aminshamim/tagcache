// Human-readable lifetimes, sizes and values for the admin panel.

/** "45s", "12m 5s", "3h 12m", "2d 4h"; null means the key never expires. */
export function formatDuration(ms: number | null | undefined): string {
  if (ms === null || ms === undefined) return 'Never';
  if (ms <= 0) return 'Expired';
  const s = Math.max(1, Math.floor(ms / 1000));
  if (s < 60) return `${s}s`;
  const m = Math.floor(s / 60);
  if (m < 60) return s % 60 ? `${m}m ${s % 60}s` : `${m}m`;
  const h = Math.floor(m / 60);
  if (h < 24) return m % 60 ? `${h}h ${m % 60}m` : `${h}h`;
  const d = Math.floor(h / 24);
  return h % 24 ? `${d}d ${h % 24}h` : `${d}d`;
}

export function timeAgo(ts: number | null | undefined, now = Date.now()): string {
  if (!ts) return '—';
  const diff = now - ts;
  if (diff < 5000) return 'just now';
  // Only the largest unit: "3h ago", not "3h 12m ago"
  return `${formatDuration(diff).split(' ')[0]} ago`;
}

export function formatBytes(n: number | null | undefined): string {
  if (n === null || n === undefined) return '—';
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / 1024 / 1024).toFixed(1)} MB`;
}

/** The server stores strings; show JSON pretty-printed when the value parses as JSON. */
export function prettyValue(raw: unknown): { text: string; isJson: boolean } {
  if (typeof raw !== 'string') return { text: JSON.stringify(raw, null, 2), isJson: true };
  try {
    const parsed = JSON.parse(raw);
    if (parsed !== null && typeof parsed === 'object') return { text: JSON.stringify(parsed, null, 2), isJson: true };
  } catch { /* plain text */ }
  return { text: raw, isJson: false };
}

/** Search box matcher: plain text matches anywhere (case-insensitive); * and ? work as wildcards over the whole key. */
export function keyMatcher(query: string): (text: string) => boolean {
  const q = query.trim().toLowerCase();
  if (!q) return () => true;
  if (!/[*?]/.test(q)) return text => text.toLowerCase().includes(q);
  const re = new RegExp('^' + q.replace(/[.+^${}()|[\]\\]/g, '\\$&').replace(/\*/g, '.*').replace(/\?/g, '.') + '$');
  return text => re.test(text.toLowerCase());
}
