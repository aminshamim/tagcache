import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import CodeMirror, { EditorView } from '@uiw/react-codemirror';
import { json as jsonLang } from '@codemirror/lang-json';
import { Check, Copy, Pencil, RefreshCw, Trash2, X } from 'lucide-react';
import { getKey } from '../api/client';
import { useUi, selectKey, openForm, askDeleteKeys } from '../store/ui';
import { formatBytes, formatDuration, prettyValue, timeAgo } from '../utils/format';
import { TagChip } from './Overlays';

function CopyButton({ text, label }: { text: string; label: string }) {
  const [done, setDone] = useState(false);
  return (
    <button type="button" className="btn btn-secondary !px-2.5 !py-1.5 text-xs" title={label} aria-label={label}
      onClick={async () => { try { await navigator.clipboard.writeText(text); setDone(true); setTimeout(() => setDone(false), 1200); } catch { /* clipboard blocked */ } }}>
      {done ? <Check size={14} className="text-brand-primary" /> : <Copy size={14} />}{done ? 'Copied' : 'Copy'}
    </button>
  );
}

/** Slide-over with everything about one key: when it expires, its tags and its full value. */
export function KeyDrawer() {
  const key = useUi(s => s.selectedKey);
  const { data, isLoading, error, refetch, isFetching } = useQuery({
    queryKey: ['key', key], queryFn: () => getKey(key!), enabled: !!key, refetchInterval: 5000,
  });
  if (!key) return null;

  const missing = !!data && (data as any).error === 'not_found';
  const value = data && !missing ? prettyValue(data.value) : null;

  return (
    <div className="fixed inset-0 z-40 bg-black/50" onMouseDown={e => { if (e.target === e.currentTarget) selectKey(null); }}>
      <aside role="dialog" aria-modal="true" aria-label={`Key ${key}`} className="absolute right-0 top-0 h-full w-full max-w-xl bg-surface border-l border-line shadow-2xl flex flex-col">
        <header className="flex items-start gap-3 p-5 border-b border-line">
          <div className="min-w-0 flex-1">
            <div className="eyebrow mb-1">Key</div>
            <h2 className="font-mono text-lg text-ink break-all">{key}</h2>
          </div>
          <CopyButton text={key} label="Copy key name" />
          <button className="btn btn-secondary !px-2 !py-1.5" onClick={() => selectKey(null)} aria-label="Close" title="Close (Esc)"><X size={16} /></button>
        </header>

        <div className="flex-1 overflow-auto p-5 space-y-6">
          {isLoading && <div className="text-sm text-gray-500">Loading…</div>}
          {error && <div className="text-sm text-red-400">Could not load this key. <button className="underline" onClick={() => refetch()}>Try again</button></div>}
          {missing && <div className="stat-box text-sm text-gray-500">This key is no longer in the cache. It has expired or was deleted.</div>}
          {data && !missing && value && (
            <>
              <dl className="grid grid-cols-3 gap-3">
                <div className="stat-box">
                  <dt className="eyebrow">Expires in</dt>
                  <dd className={`font-display text-xl font-bold mt-1 ${data.ttl_ms !== null && data.ttl_ms < 60000 ? 'text-brand-amber' : 'text-ink'}`}>{formatDuration(data.ttl_ms)}</dd>
                </div>
                <div className="stat-box">
                  <dt className="eyebrow">Added</dt>
                  <dd className="font-display text-xl font-bold mt-1 text-ink" title={data.created_ms ? new Date(data.created_ms).toLocaleString() : ''}>{timeAgo(data.created_ms)}</dd>
                </div>
                <div className="stat-box">
                  <dt className="eyebrow">Size</dt>
                  <dd className="font-display text-xl font-bold mt-1 text-ink">{formatBytes(new Blob([typeof data.value === 'string' ? data.value : JSON.stringify(data.value)]).size)}</dd>
                </div>
              </dl>

              <section>
                <div className="eyebrow mb-2">Tags</div>
                {data.tags.length > 0
                  ? <div className="flex flex-wrap gap-1.5">{data.tags.map(t => <TagChip key={t} tag={t} onClick={() => selectKey(null)} />)}</div>
                  : <div className="text-sm text-gray-500">No tags. This key can only be removed by name.</div>}
              </section>

              <section>
                <div className="flex items-center justify-between mb-2">
                  <div className="eyebrow">Value <span className="text-gray-500 normal-case tracking-normal">· {value.isJson ? 'JSON' : 'text'}</span></div>
                  <CopyButton text={value.text} label="Copy value" />
                </div>
                <CodeMirror theme="dark" value={value.text} editable={false} maxHeight="55vh"
                  basicSetup={{ lineNumbers: value.isJson, highlightActiveLine: false, foldGutter: value.isJson }}
                  extensions={[EditorView.lineWrapping, ...(value.isJson ? [jsonLang()] : [])]} />
              </section>
            </>
          )}
        </div>

        <footer className="flex items-center gap-2 p-4 border-t border-line">
          <button className="btn btn-secondary" onClick={() => refetch()} title="Reload from the server"><RefreshCw size={14} className={isFetching ? 'animate-spin' : ''} />Refresh</button>
          <div className="flex-1" />
          {data && !missing && value && (
            <>
              <button className="btn btn-secondary" onClick={() => openForm({ key, value: value.text, isJson: value.isJson, tags: data.tags, ttl_ms: data.ttl_ms, editing: true })}><Pencil size={14} />Edit</button>
              <button className="btn btn-danger" onClick={() => askDeleteKeys([key])}><Trash2 size={14} />Delete</button>
            </>
          )}
        </footer>
      </aside>
    </div>
  );
}
