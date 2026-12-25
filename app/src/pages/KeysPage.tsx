import { useEffect, useMemo, useState } from 'react';
import { useSearchParams } from 'react-router-dom';
import { ArrowDown, ArrowUp, Plus, RefreshCw, Search, Trash2, X } from 'lucide-react';
import type { KeyEntry } from '../api/client';
import { useKeys, useUi, selectKey, openForm, askDeleteKeys, askClearTag } from '../store/ui';
import { formatBytes, formatDuration, keyMatcher, timeAgo } from '../utils/format';
import { EmptyState, TagChip } from '../components/Overlays';

type SortCol = 'key' | 'size' | 'ttl' | 'created';
const sortValue: Record<SortCol, (k: KeyEntry) => number | string> = {
  key: k => k.key, size: k => k.size, ttl: k => k.ttl ?? Infinity, created: k => k.created_ms ?? 0,
};
const PAGE = 200;

/** Every key in the cache: search as you type, filter by tag, open one for details, delete one or many. */
export default function KeysPage() {
  const { data: keys = [], isLoading, error, refetch, isFetching } = useKeys();
  const selectedKey = useUi(s => s.selectedKey);
  const [params, setParams] = useSearchParams();
  const q = params.get('q') ?? '';
  const tag = params.get('tag');
  const [sort, setSort] = useState<{ col: SortCol; asc: boolean }>({ col: 'created', asc: false });
  const [checked, setChecked] = useState<Set<string>>(new Set());
  const [shown, setShown] = useState(PAGE);

  const setParam = (name: string, value: string | null) =>
    setParams(p => { if (value) p.set(name, value); else p.delete(name); return p; }, { replace: true });

  // "Add key" links from elsewhere land here with ?new=1
  useEffect(() => { if (params.get('new')) { openForm({}); setParam('new', null); } }, [params]);
  useEffect(() => setShown(PAGE), [q, tag]);

  const rows = useMemo(() => {
    const match = keyMatcher(q);
    const found = keys.filter(k => (!tag || k.tags.includes(tag)) && (match(k.key) || k.tags.some(match)));
    const val = sortValue[sort.col];
    return found.sort((a, b) => { const x = val(a), y = val(b); return (x < y ? -1 : x > y ? 1 : 0) * (sort.asc ? 1 : -1); });
  }, [keys, q, tag, sort]);

  const picked = rows.filter(k => checked.has(k.key)).map(k => k.key);
  const visible = rows.slice(0, shown);
  const allPicked = visible.length > 0 && visible.every(k => checked.has(k.key));
  const toggle = (key: string) => setChecked(prev => { const next = new Set(prev); if (!next.delete(key)) next.add(key); return next; });
  const filtered = !!q || !!tag;

  const Th = ({ col, children, className = '' }: { col: SortCol; children: React.ReactNode; className?: string }) => (
    <th className={`py-2.5 px-3 font-normal ${className}`} aria-sort={sort.col === col ? (sort.asc ? 'ascending' : 'descending') : 'none'}>
      <button onClick={() => setSort(s => ({ col, asc: s.col === col ? !s.asc : col === 'key' }))}
        className={`inline-flex items-center gap-1 font-mono text-[11px] uppercase tracking-widest hover:text-ink ${sort.col === col ? 'text-brand-primary' : 'text-gray-500'}`}>
        {children}{sort.col === col && (sort.asc ? <ArrowUp size={12} /> : <ArrowDown size={12} />)}
      </button>
    </th>
  );

  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-3xl font-bold text-ink">Keys</h1>
        <p className="text-sm text-gray-500 mt-1">Everything stored in the cache right now. Click a key to see its value.</p>
      </div>

      <div className="dashboard-card">
        <div className="flex flex-wrap items-center gap-3 p-3 border-b border-line">
          <div className="search-pill flex-1 min-w-[16rem] !rounded-lg">
            <Search size={16} className="text-gray-400 shrink-0" aria-hidden="true" />
            <input id="key-search" type="search" autoFocus value={q} onChange={e => setParam('q', e.target.value)} aria-label="Search keys"
              placeholder="Search by key or tag…  (use * as a wildcard, e.g. user:*)" className="flex-1 !border-0 font-mono text-sm py-0.5 min-w-0" />
            {!q && <kbd className="hidden sm:block text-[11px] text-gray-400 border border-line rounded px-1.5">/</kbd>}
          </div>
          {tag && (
            <span className="pill">tag: {tag}
              <button onClick={() => setParam('tag', null)} aria-label="Remove tag filter" className="hover:text-ink"><X size={13} /></button>
            </span>
          )}
          <span className="text-sm text-gray-500 tabular-nums">
            {filtered ? `${rows.length.toLocaleString()} of ${keys.length.toLocaleString()}` : keys.length.toLocaleString()} {keys.length === 1 ? 'key' : 'keys'}
          </span>
          <button className="btn btn-secondary !px-2.5" onClick={() => refetch()} title="Refresh now (updates every 5 seconds)" aria-label="Refresh">
            <RefreshCw size={15} className={isFetching ? 'animate-spin' : ''} />
          </button>
        </div>

        {(picked.length > 0 || (tag && rows.length > 0)) && (
          <div className="flex flex-wrap items-center gap-3 px-3 py-2 border-b border-line bg-brand-primary/5 text-sm">
            {picked.length > 0 ? (
              <>
                <span className="text-ink">{picked.length.toLocaleString()} selected</span>
                <button className="btn btn-danger !py-1 text-xs" onClick={() => askDeleteKeys(picked)}><Trash2 size={13} />Delete selected</button>
                <button className="text-gray-500 hover:text-ink text-xs" onClick={() => setChecked(new Set())}>Clear selection</button>
              </>
            ) : (
              <>
                <span className="text-gray-500">Showing keys tagged <span className="font-mono text-ink">{tag}</span>.</span>
                <button className="btn btn-danger !py-1 text-xs" onClick={() => askClearTag(tag!, keys.filter(k => k.tags.includes(tag!)).length)}><Trash2 size={13} />Delete all keys with this tag</button>
              </>
            )}
          </div>
        )}

        {error ? (
          <EmptyState title="Could not load keys">The server did not answer. <button className="btn btn-secondary" onClick={() => refetch()}>Try again</button></EmptyState>
        ) : isLoading ? (
          <EmptyState title="Loading keys…" />
        ) : keys.length === 0 ? (
          <EmptyState title="The cache is empty">Keys appear here as soon as your application stores them.<button className="btn btn-primary" onClick={() => openForm({})}><Plus size={16} />Add a key by hand</button></EmptyState>
        ) : rows.length === 0 ? (
          <EmptyState title="No keys match">Nothing matches {q && <>“{q}”</>}{q && tag && ' with '}{tag && <>the tag “{tag}”</>}.<button className="btn btn-secondary" onClick={() => setParams({}, { replace: true })}>Clear filters</button></EmptyState>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-sm">
              <thead>
                <tr className="text-left border-b border-line">
                  <th className="py-2.5 pl-4 pr-1 w-8">
                    <input type="checkbox" aria-label="Select all shown" checked={allPicked}
                      onChange={() => setChecked(allPicked ? new Set() : new Set(visible.map(k => k.key)))} />
                  </th>
                  <Th col="key">Key</Th>
                  <th className="py-2.5 px-3 font-mono text-[11px] uppercase tracking-widest font-normal text-gray-500">Tags</th>
                  <Th col="size" className="text-right">Size</Th>
                  <Th col="ttl" className="text-right">Expires in</Th>
                  <Th col="created" className="text-right pr-4">Added</Th>
                </tr>
              </thead>
              <tbody>
                {visible.map(k => (
                  <tr key={k.key} onClick={() => selectKey(k.key)}
                    className={`border-b border-line last:border-0 cursor-pointer hover:bg-white/[0.03] ${selectedKey === k.key ? 'bg-brand-primary/10' : ''}`}>
                    <td className="py-2 pl-4 pr-1" onClick={e => e.stopPropagation()}>
                      <input type="checkbox" aria-label={`Select ${k.key}`} checked={checked.has(k.key)} onChange={() => toggle(k.key)} />
                    </td>
                    <td className="py-2 px-3 max-w-[28rem]">
                      <button className="font-mono text-ink hover:text-brand-primary text-left truncate block max-w-full" title={k.key}>{k.key}</button>
                    </td>
                    <td className="py-2 px-3">
                      <div className="flex flex-wrap gap-1">
                        {k.tags.slice(0, 4).map(t => <TagChip key={t} tag={t} />)}
                        {k.tags.length > 4 && <span className="text-xs text-gray-500 self-center">+{k.tags.length - 4}</span>}
                        {k.tags.length === 0 && <span className="text-gray-400">—</span>}
                      </div>
                    </td>
                    <td className="py-2 px-3 text-right text-gray-500 tabular-nums whitespace-nowrap">{formatBytes(k.size)}</td>
                    <td className={`py-2 px-3 text-right tabular-nums whitespace-nowrap ${k.ttl !== null && k.ttl < 60000 ? 'text-brand-amber' : 'text-gray-700'}`}>{formatDuration(k.ttl)}</td>
                    <td className="py-2 px-3 pr-4 text-right text-gray-500 tabular-nums whitespace-nowrap" title={k.created_ms ? new Date(k.created_ms).toLocaleString() : ''}>{timeAgo(k.created_ms)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
            {rows.length > shown && (
              <div className="p-3 text-center border-t border-line">
                <button className="btn btn-secondary" onClick={() => setShown(shown + PAGE)}>Show {Math.min(PAGE, rows.length - shown)} more ({(rows.length - shown).toLocaleString()} hidden)</button>
              </div>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
