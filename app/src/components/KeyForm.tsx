import { useMemo, useState } from 'react';
import CodeMirror, { EditorView } from '@uiw/react-codemirror';
import { json as jsonLang } from '@codemirror/lang-json';
import { X } from 'lucide-react';
import { api } from '../api/client';
import { useUi, useKeys, openForm, selectKey, refresh, toast, errorText, type KeyDraft } from '../store/ui';
import { formatDuration } from '../utils/format';

const PRESETS: { label: string; ms: number | null }[] = [
  { label: '1 minute', ms: 60_000 }, { label: '1 hour', ms: 3_600_000 }, { label: '1 day', ms: 86_400_000 },
  { label: '7 days', ms: 604_800_000 }, { label: 'Never', ms: null },
];
const UNITS = [{ label: 'seconds', ms: 1000 }, { label: 'minutes', ms: 60_000 }, { label: 'hours', ms: 3_600_000 }, { label: 'days', ms: 86_400_000 }];
const SAMPLE = JSON.stringify({ id: 42, name: 'Amina', email: 'amina@example.com', plan: 'pro' }, null, 2);

/** Add or edit a key. Rendered only while a draft is open, so its state starts fresh each time. */
export function KeyForm() {
  const draft = useUi(s => s.form);
  return draft ? <Form draft={draft} /> : null;
}

function Form({ draft }: { draft: KeyDraft }) {
  const { data: keys = [] } = useKeys();
  const [key, setKey] = useState(draft.key ?? '');
  const [isJson, setIsJson] = useState(draft.isJson ?? true);
  const [value, setValue] = useState(draft.value ?? '');
  const [tags, setTags] = useState<string[]>(draft.tags ?? []);
  const [tagText, setTagText] = useState('');
  // Lifetime: a preset, or a custom number + unit. An edited key starts on "keep what is left".
  const remaining = draft.editing && draft.ttl_ms != null ? draft.ttl_ms : null;
  const presets = remaining ? [{ label: `Keep the ${formatDuration(remaining)} left`, ms: remaining }, ...PRESETS] : PRESETS;
  const [preset, setPreset] = useState<number | null | 'custom'>(draft.editing ? remaining : 3_600_000);
  const [num, setNum] = useState('30');
  const [unit, setUnit] = useState(60_000);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const allTags = useMemo(() => [...new Set(keys.flatMap(k => k.tags))].sort(), [keys]);
  const jsonError = useMemo(() => {
    if (!isJson || !value.trim()) return null;
    try { JSON.parse(value); return null; } catch (e: any) { return String(e.message); }
  }, [isJson, value]);
  const replaces = !draft.editing && keys.some(k => k.key === key.trim());
  const ttlMs = preset === 'custom' ? Math.round(Number(num) * unit) : preset;

  function addTags(text: string) {
    const next = text.split(/[,\s]+/).map(t => t.trim()).filter(Boolean);
    if (next.length) setTags(prev => [...new Set([...prev, ...next])]);
    setTagText('');
  }

  async function save(e: React.FormEvent) {
    e.preventDefault();
    const name = key.trim();
    const allTagsNow = [...new Set([...tags, ...tagText.split(/[,\s]+/).filter(Boolean)])];
    if (!name) return setError('Give the key a name.');
    if (isJson && !value.trim()) return setError('Enter a JSON value, or switch to plain text.');
    if (jsonError) return setError('The value is not valid JSON. Fix it, or switch to plain text.');
    if (preset === 'custom' && !(Number(num) > 0)) return setError('The lifetime must be a number above zero.');
    setSaving(true); setError(null);
    try {
      await api.put(`/keys/${encodeURIComponent(name)}`, { value: isJson ? JSON.parse(value) : value, tags: allTagsNow, ...(ttlMs !== null ? { ttl_ms: ttlMs } : {}) });
      toast(`Saved "${name}"`);
      openForm(null);
      selectKey(name);
      await refresh();
    } catch (err) { setError(errorText(err)); }
    finally { setSaving(false); }
  }

  const label = 'eyebrow block mb-2';
  const field = 'w-full border rounded-lg px-3 py-2 font-mono text-sm';

  return (
    <div className="fixed inset-0 z-50 bg-black/70 backdrop-blur-sm flex items-start justify-center p-4 overflow-auto" onMouseDown={e => { if (e.target === e.currentTarget) openForm(null); }}>
      <form onSubmit={save} role="dialog" aria-modal="true" aria-labelledby="key-form-title"
        onKeyDown={e => { if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) save(e); }}
        className="dashboard-card shadow-2xl w-full max-w-2xl my-8">
        <header className="flex items-center justify-between p-5 border-b border-line">
          <h2 id="key-form-title" className="text-xl font-bold text-ink">{draft.editing ? 'Edit key' : 'Add a key'}</h2>
          <button type="button" className="btn btn-secondary !px-2 !py-1.5" onClick={() => openForm(null)} aria-label="Close" title="Close (Esc)"><X size={16} /></button>
        </header>

        <div className="p-5 space-y-5">
          <div>
            <label htmlFor="kf-key" className={label}>Key name</label>
            <input id="kf-key" autoFocus={!draft.editing} readOnly={draft.editing} value={key} onChange={e => setKey(e.target.value)}
              placeholder="user:42" className={`${field} ${draft.editing ? 'opacity-60' : ''}`} />
            {replaces && <p className="text-xs text-brand-amber mt-1.5">A key with this name already exists. Saving replaces its value, tags and lifetime.</p>}
          </div>

          <div>
            <div className="flex items-center justify-between mb-2">
              <label className="eyebrow">Value</label>
              <div className="flex items-center gap-2 text-xs">
                {isJson && !value.trim() && <button type="button" className="text-brand-primary hover:underline" onClick={() => setValue(SAMPLE)}>Insert an example</button>}
                {isJson && value.trim() && !jsonError && <button type="button" className="text-brand-primary hover:underline" onClick={() => setValue(JSON.stringify(JSON.parse(value), null, 2))}>Tidy up</button>}
                <div className="inline-flex rounded-lg border border-line overflow-hidden" role="group" aria-label="Value type">
                  {[['JSON', true], ['Plain text', false]].map(([name, json]) => (
                    <button key={String(name)} type="button" aria-pressed={isJson === json} onClick={() => setIsJson(json as boolean)}
                      className={`px-3 py-1 ${isJson === json ? 'bg-brand-primary/15 text-brand-primary' : 'text-gray-500 hover:text-ink'}`}>{name}</button>
                  ))}
                </div>
              </div>
            </div>
            <CodeMirror theme="dark" value={value} onChange={setValue} height="200px" autoFocus={draft.editing}
              placeholder={isJson ? '{ "name": "Amina" }' : 'Any text'}
              basicSetup={{ lineNumbers: isJson, highlightActiveLine: false }} extensions={[EditorView.lineWrapping, ...(isJson ? [jsonLang()] : [])]} />
            {jsonError && <p className="text-xs text-red-400 mt-1.5">Not valid JSON yet: {jsonError}</p>}
          </div>

          <div>
            <label htmlFor="kf-tags" className={label}>Tags <span className="text-gray-500 normal-case tracking-normal">· optional, used to clear related keys together</span></label>
            <div className="flex flex-wrap items-center gap-1.5 border border-line rounded-lg px-2 py-1.5 focus-within:border-brand-primary" style={{ background: 'rgba(2,8,6,0.75)' }}>
              {tags.map(t => (
                <span key={t} className="tag-badge inline-flex items-center gap-1">{t}
                  <button type="button" aria-label={`Remove tag ${t}`} onClick={() => setTags(tags.filter(x => x !== t))} className="hover:text-ink"><X size={11} /></button>
                </span>
              ))}
              <input id="kf-tags" list="kf-all-tags" value={tagText} placeholder={tags.length ? '' : 'Type a tag and press Enter'}
                onChange={e => /[,\s]/.test(e.target.value) ? addTags(e.target.value) : setTagText(e.target.value)}
                onBlur={() => addTags(tagText)}
                onKeyDown={e => {
                  if (e.key === 'Enter' && !e.metaKey && !e.ctrlKey) { e.preventDefault(); addTags(tagText); }
                  if (e.key === 'Backspace' && !tagText) setTags(tags.slice(0, -1));
                }}
                className="flex-1 min-w-[10rem] !bg-transparent !border-0 !shadow-none px-1 py-1 font-mono text-sm" />
              <datalist id="kf-all-tags">{allTags.filter(t => !tags.includes(t)).map(t => <option key={t} value={t} />)}</datalist>
            </div>
          </div>

          <div>
            <div className={label} id="kf-ttl">Keep it for</div>
            <div className="flex flex-wrap items-center gap-2" role="group" aria-labelledby="kf-ttl">
              {[...presets, { label: 'Custom', ms: 'custom' as const }].map(p => (
                <button key={p.label} type="button" aria-pressed={preset === p.ms} onClick={() => setPreset(p.ms)}
                  className={`rounded-full border px-3 py-1.5 text-sm ${preset === p.ms ? 'border-brand-primary/50 bg-brand-primary/15 text-brand-primary' : 'border-line text-gray-600 hover:text-ink'}`}>{p.label}</button>
              ))}
            </div>
            {preset === 'custom' && (
              <div className="flex items-center gap-2 mt-3">
                <input type="number" min="1" aria-label="Lifetime" value={num} onChange={e => setNum(e.target.value)} className="w-28 border rounded-lg px-3 py-2 text-sm" />
                <select aria-label="Unit" value={unit} onChange={e => setUnit(Number(e.target.value))} className="border rounded-lg px-3 py-2 text-sm">
                  {UNITS.map(u => <option key={u.label} value={u.ms}>{u.label}</option>)}
                </select>
              </div>
            )}
            <p className="text-xs text-gray-500 mt-2">
              {ttlMs === null ? 'The key stays until someone deletes it or clears one of its tags.' : Number(ttlMs) > 0 ? `The key is removed automatically after ${formatDuration(ttlMs)}.` : ''}
            </p>
          </div>

          {error && <div role="alert" className="text-red-400 text-sm bg-red-50 border border-red-100 rounded-lg p-3">{error}</div>}
        </div>

        <footer className="flex items-center justify-end gap-3 p-4 border-t border-line">
          <button type="button" className="btn btn-secondary" onClick={() => openForm(null)}>Cancel</button>
          <button type="submit" disabled={saving} className="btn btn-primary disabled:opacity-60">{saving ? 'Saving…' : draft.editing ? 'Save changes' : 'Add key'}</button>
        </footer>
      </form>
    </div>
  );
}
