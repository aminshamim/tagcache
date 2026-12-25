import { useMemo, useState } from 'react';
import { Link } from 'react-router-dom';
import { Search, Trash2 } from 'lucide-react';
import { useKeys, askClearTag } from '../store/ui';
import { formatBytes, keyMatcher } from '../utils/format';
import { EmptyState } from '../components/Overlays';

/** Every tag in use, how many keys carry it, and one button to remove them all together. */
export default function TagsPage() {
  const { data: keys = [], isLoading, error, refetch } = useKeys();
  const [q, setQ] = useState('');

  const tags = useMemo(() => {
    const byTag = new Map<string, { count: number; bytes: number }>();
    for (const k of keys) for (const t of k.tags) {
      const row = byTag.get(t) ?? { count: 0, bytes: 0 };
      row.count++; row.bytes += k.size;
      byTag.set(t, row);
    }
    return [...byTag].map(([tag, v]) => ({ tag, ...v })).sort((a, b) => b.count - a.count || a.tag.localeCompare(b.tag));
  }, [keys]);
  const rows = tags.filter(t => keyMatcher(q)(t.tag));
  const max = Math.max(1, ...tags.map(t => t.count));
  const untagged = keys.filter(k => k.tags.length === 0).length;

  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-3xl font-bold text-ink">Tags</h1>
        <p className="text-sm text-gray-500 mt-1">A tag groups related keys. Clearing a tag removes every key that carries it, in one step.</p>
      </div>

      <div className="dashboard-card">
        <div className="flex flex-wrap items-center gap-3 p-3 border-b border-line">
          <div className="search-pill flex-1 min-w-[14rem] !rounded-lg">
            <Search size={16} className="text-gray-400 shrink-0" aria-hidden="true" />
            <input type="search" value={q} onChange={e => setQ(e.target.value)} aria-label="Filter tags" placeholder="Filter tags…" className="flex-1 !border-0 font-mono text-sm py-0.5 min-w-0" />
          </div>
          <span className="text-sm text-gray-500 tabular-nums">{tags.length.toLocaleString()} {tags.length === 1 ? 'tag' : 'tags'}{untagged > 0 && ` · ${untagged.toLocaleString()} ${untagged === 1 ? 'key' : 'keys'} without a tag`}</span>
        </div>

        {error ? (
          <EmptyState title="Could not load tags">The server did not answer. <button className="btn btn-secondary" onClick={() => refetch()}>Try again</button></EmptyState>
        ) : isLoading ? (
          <EmptyState title="Loading tags…" />
        ) : tags.length === 0 ? (
          <EmptyState title="No tags yet">Tags appear here when keys are stored with them. You can add tags when you add or edit a key.</EmptyState>
        ) : rows.length === 0 ? (
          <EmptyState title="No tags match">Nothing matches “{q}”.<button className="btn btn-secondary" onClick={() => setQ('')}>Clear filter</button></EmptyState>
        ) : (
          <ul>
            {rows.map(t => (
              <li key={t.tag} className="flex flex-wrap items-center gap-x-4 gap-y-2 px-4 py-3 border-b border-line last:border-0 hover:bg-white/[0.03]">
                <Link to={`/ui/keys?tag=${encodeURIComponent(t.tag)}`} className="font-mono text-ink hover:text-brand-primary truncate w-56 max-w-full" title={`Show keys tagged "${t.tag}"`}>{t.tag}</Link>
                <div className="flex-1 min-w-[8rem] flex items-center gap-3">
                  <div className="h-1.5 flex-1 rounded-full bg-gray-200 overflow-hidden" aria-hidden="true">
                    <div className="h-full rounded-full bg-brand-primary" style={{ width: `${Math.max(2, (t.count / max) * 100)}%` }} />
                  </div>
                  <span className="text-sm text-ink tabular-nums w-24 text-right">{t.count.toLocaleString()} {t.count === 1 ? 'key' : 'keys'}</span>
                  <span className="text-sm text-gray-500 tabular-nums w-20 text-right hidden sm:block">{formatBytes(t.bytes)}</span>
                </div>
                <div className="flex items-center gap-2">
                  <Link to={`/ui/keys?tag=${encodeURIComponent(t.tag)}`} className="btn btn-secondary !py-1 text-xs">View keys</Link>
                  <button className="btn btn-danger !py-1 text-xs" onClick={() => askClearTag(t.tag, t.count)}><Trash2 size={13} />Clear tag</button>
                </div>
              </li>
            ))}
          </ul>
        )}
      </div>
    </div>
  );
}
