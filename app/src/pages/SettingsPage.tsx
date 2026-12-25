import { useState } from 'react';
import { api, setAuthToken } from '../api/client';
import { useAuthStore } from '../store/auth';
import { useQuery } from '@tanstack/react-query';
import { useKeys, askFlushAll, errorText, refresh, toast } from '../store/ui';
import { formatBytes } from '../utils/format';

const POLICIES: Record<string, string> = {
  'allkeys-lru': 'Remove the key that was read longest ago. Best for most caches.',
  'allkeys-lfu': 'Remove the key that is read least often. Good when a few keys are much hotter than the rest.',
  'allkeys-random': 'Remove any key. Cheapest, for when all keys are equally likely to be needed.',
  'volatile-lru': 'Like "least recently used", but only among keys that have a lifetime. Keys set to never expire are kept.',
  'volatile-lfu': 'Like "least frequently used", but only among keys that have a lifetime.',
  'volatile-random': 'Remove any key that has a lifetime.',
  'volatile-ttl': 'Remove the key that is closest to expiring. Keys set to never expire are kept.',
  'noeviction': 'Remove nothing. New writes are refused with an error until space is freed.',
};
const POLICY_LABELS: Record<string, string> = {
  'allkeys-lru': 'Least recently used (recommended)', 'allkeys-lfu': 'Least frequently used', 'allkeys-random': 'Random key',
  'volatile-lru': 'Least recently used, expiring keys only', 'volatile-lfu': 'Least frequently used, expiring keys only',
  'volatile-random': 'Random expiring key', 'volatile-ttl': 'Closest to expiring', 'noeviction': 'Refuse new writes',
};

interface Eviction { max_memory_mb: number; policy: string; policies: string[]; used_bytes: number; evictions: number }

/** Memory limit and what to remove when the cache is full. Applies at once; no restart. */
function MemoryLimit() {
  const { data, error } = useQuery({ queryKey: ['eviction'], queryFn: async () => (await api.get('/config/eviction')).data as Eviction, refetchInterval: 5000 });
  const [limited, setLimited] = useState<boolean | null>(null);
  const [mb, setMb] = useState<string | null>(null);
  const [policy, setPolicy] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  if (error) return <p className="text-sm text-red-400">Could not load the memory settings. This server may be older than the admin panel.</p>;
  if (!data) return <p className="text-sm text-gray-500">Loading…</p>;

  // Form values fall back to what the server has until the user edits them
  const isLimited = limited ?? data.max_memory_mb > 0;
  const mbText = mb ?? String(data.max_memory_mb || 256);
  const chosen = policy ?? data.policy;
  const wanted = isLimited ? Number(mbText) : 0;
  const valid = !isLimited || (Number.isInteger(wanted) && wanted >= 1);
  const dirty = wanted !== data.max_memory_mb || chosen !== data.policy;
  const limitBytes = data.max_memory_mb * 1024 * 1024;
  const pct = limitBytes ? Math.min(100, (data.used_bytes / limitBytes) * 100) : 0;
  const shrinks = valid && wanted > 0 && wanted * 1024 * 1024 < data.used_bytes;

  async function save() {
    setSaving(true);
    try {
      await api.put('/config/eviction', { max_memory_mb: wanted, policy: chosen });
      setLimited(null); setMb(null); setPolicy(null);
      await refresh();
      toast(wanted ? `Memory limit set to ${wanted} MB` : 'Memory limit removed');
    } catch (e) { toast(errorText(e), true); }
    finally { setSaving(false); }
  }

  return (
    <div className="space-y-5">
      <div>
        <div className="flex items-baseline justify-between text-sm">
          <span className="text-ink">{formatBytes(data.used_bytes)} in use{limitBytes > 0 && <span className="text-gray-500"> of {formatBytes(limitBytes)}</span>}</span>
          <span className="text-gray-500">{data.evictions.toLocaleString()} keys removed to make room so far</span>
        </div>
        {limitBytes > 0 && (
          <div className="h-2 mt-2 rounded-full bg-gray-200 overflow-hidden" role="progressbar" aria-valuenow={Math.round(pct)} aria-valuemin={0} aria-valuemax={100} aria-label="Memory in use">
            <div className={`h-full rounded-full ${pct > 90 ? 'bg-brand-amber' : 'bg-brand-primary'}`} style={{ width: `${Math.max(1, pct)}%` }} />
          </div>
        )}
      </div>

      <fieldset className="space-y-2">
        <legend className="eyebrow mb-2">Memory limit</legend>
        <label className="flex items-center gap-2 text-sm text-ink"><input type="radio" name="limit" checked={!isLimited} onChange={() => setLimited(false)} />No limit <span className="text-gray-500">· keep everything until it expires or is deleted</span></label>
        <label className="flex flex-wrap items-center gap-2 text-sm text-ink"><input type="radio" name="limit" checked={isLimited} onChange={() => setLimited(true)} />Limit stored data to
          <input type="number" min="1" step="1" aria-label="Memory limit in megabytes" value={mbText} disabled={!isLimited} onChange={e => setMb(e.target.value)} className="w-28 border rounded-lg px-3 py-1.5 text-sm disabled:opacity-40" /> MB
        </label>
        {isLimited && !valid && <p className="text-xs text-red-400">Enter a whole number of megabytes, 1 or more.</p>}
        {shrinks && <p className="text-xs text-brand-amber">This is below what is stored now. {chosen === 'noeviction' ? 'New writes will be refused until enough keys expire or are deleted.' : 'Keys will be removed as new ones are written, until the cache fits.'}</p>}
      </fieldset>

      <div>
        <label htmlFor="eviction-policy" className="eyebrow block mb-2">When the cache is full</label>
        <select id="eviction-policy" value={chosen} onChange={e => setPolicy(e.target.value)} className="border rounded-lg px-3 py-2 text-sm w-full max-w-md">
          {[...Object.keys(POLICY_LABELS).filter(p => data.policies.includes(p)), ...data.policies.filter(p => !(p in POLICY_LABELS))].map(p => <option key={p} value={p}>{POLICY_LABELS[p] ?? p}</option>)}
        </select>
        <p className="text-sm text-gray-500 mt-2">{POLICIES[chosen]} <span className="font-mono text-xs text-gray-400">({chosen})</span></p>
        {!isLimited && <p className="text-xs text-gray-500 mt-1">Only used once a memory limit is set.</p>}
      </div>

      <div className="flex items-center gap-3">
        <button onClick={save} disabled={!dirty || !valid || saving} className="btn btn-primary disabled:opacity-40">{saving ? 'Saving…' : 'Save'}</button>
        {dirty && <button onClick={() => { setLimited(null); setMb(null); setPolicy(null); }} className="btn btn-secondary">Discard changes</button>}
        <span className="text-xs text-gray-500">Applies immediately and is saved to the configuration file.</span>
      </div>
    </div>
  );
}

export default function SettingsPage() {
  const [rotating, setRotating] = useState(false);
  const [sure, setSure] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const keyCount = useKeys().data?.length ?? 0;

  async function rotate() {
    setRotating(true); setErr(null);
    try { await api.post('/auth/rotate'); setAuthToken(null); useAuthStore.getState().logout(); }
    catch (e) { setErr(errorText(e)); setRotating(false); }
  }

  return (
    <div className="space-y-5 max-w-3xl">
      <div>
        <h1 className="text-3xl font-bold text-ink">Settings</h1>
        <p className="text-sm text-gray-500 mt-1">Memory limit, sign-in details and actions that affect the whole cache.</p>
      </div>

      <section className="dashboard-card p-6 space-y-4">
        <div>
          <h2 className="text-lg font-semibold text-ink">Memory limit</h2>
          <p className="text-sm text-gray-500">How much data the cache may hold, and which keys go first when it is full.</p>
        </div>
        <MemoryLimit />
      </section>

      <section className="dashboard-card p-6 space-y-3">
        <h2 className="text-lg font-semibold text-ink">Replace the username and password</h2>
        <p className="text-sm text-gray-500">The server creates a new random username and password and signs everyone out, including you. The new ones are <strong className="text-ink">not shown here</strong>: read them from the server configuration file (<code>tagcache.conf</code>) before you can sign in again.</p>
        {!sure
          ? <button onClick={() => setSure(true)} className="btn btn-secondary">Replace credentials…</button>
          : <div className="flex flex-wrap items-center gap-3">
              <span className="text-sm text-brand-amber">Do you have access to the configuration file?</span>
              <button onClick={rotate} disabled={rotating} className="btn btn-danger">{rotating ? 'Replacing…' : 'Yes, replace and sign me out'}</button>
              <button onClick={() => setSure(false)} className="btn btn-secondary">Cancel</button>
            </div>}
        {err && <div role="alert" className="text-red-400 text-sm">{err}</div>}
      </section>

      <section className="dashboard-card p-6 space-y-3" style={{ borderColor: 'rgba(248,113,113,0.3)' }}>
        <h2 className="text-lg font-semibold text-red-400">Danger zone</h2>
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div>
            <div className="text-sm text-ink font-medium">Empty the whole cache</div>
            <p className="text-sm text-gray-500">Removes all {keyCount.toLocaleString()} keys. To remove only some, clear a tag on the Tags page instead.</p>
          </div>
          <button onClick={() => askFlushAll(keyCount)} disabled={keyCount === 0} className="btn btn-danger disabled:opacity-40">Empty the cache…</button>
        </div>
      </section>
    </div>
  );
}
