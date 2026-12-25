import { useState } from 'react';
import { Link } from 'react-router-dom';
import { AlertTriangle, CheckCircle2, XCircle } from 'lucide-react';
import { useUi, closeConfirm, refresh, toast, errorText } from '../store/ui';

/** A tag that links to the Keys page filtered by that tag. */
export function TagChip({ tag, onClick }: { tag: string; onClick?: () => void }) {
  return (
    <Link to={`/ui/keys?tag=${encodeURIComponent(tag)}`} onClick={e => { e.stopPropagation(); onClick?.(); }}
      title={`Show keys tagged "${tag}"`} className="tag-badge hover:brightness-125">{tag}</Link>
  );
}

export function EmptyState({ title, children }: { title: string; children?: React.ReactNode }) {
  return (
    <div className="text-center py-14 px-6">
      <div className="font-display text-lg font-bold text-ink">{title}</div>
      <div className="text-sm text-gray-500 mt-1 flex flex-col items-center gap-4">{children}</div>
    </div>
  );
}

/** Confirmation for anything that removes data, and the toasts that report the result. */
export function Overlays() {
  const { confirm, toasts } = useUi();
  const [busy, setBusy] = useState(false);

  async function run() {
    if (!confirm) return;
    setBusy(true);
    try { await confirm.run(); await refresh(); }
    catch (e) { toast(errorText(e), true); }
    finally { setBusy(false); closeConfirm(); }
  }

  return (
    <>
      {confirm && (
        <div className="fixed inset-0 z-[60] bg-black/70 backdrop-blur-sm flex items-center justify-center p-4" onMouseDown={e => { if (e.target === e.currentTarget && !busy) closeConfirm(); }}>
          <div role="alertdialog" aria-modal="true" aria-labelledby="confirm-title" className="dashboard-card shadow-2xl p-6 w-full max-w-md">
            <div className="flex gap-4">
              <div className="w-10 h-10 shrink-0 rounded-full bg-red-100 text-red-400 flex items-center justify-center"><AlertTriangle size={20} aria-hidden="true" /></div>
              <div className="min-w-0">
                <h2 id="confirm-title" className="text-lg font-bold text-ink break-words">{confirm.title}</h2>
                <p className="text-sm text-gray-500 mt-1 break-words">{confirm.body}</p>
              </div>
            </div>
            <div className="flex gap-3 justify-end mt-6">
              <button autoFocus onClick={closeConfirm} disabled={busy} className="btn btn-secondary">Cancel</button>
              <button onClick={run} disabled={busy} className="btn bg-red-600 hover:bg-red-700 text-white disabled:opacity-60">{busy ? 'Working…' : confirm.action}</button>
            </div>
          </div>
        </div>
      )}
      <div className="fixed bottom-5 left-1/2 -translate-x-1/2 z-[70] flex flex-col items-center gap-2" role="status" aria-live="polite">
        {toasts.map(t => (
          <div key={t.id} className={`flex items-center gap-2 rounded-xl border px-4 py-2.5 text-sm shadow-2xl bg-raised ${t.bad ? 'border-red-400/40 text-red-800' : 'border-brand-primary/35 text-ink'}`}>
            {t.bad ? <XCircle size={16} className="text-red-400" aria-hidden="true" /> : <CheckCircle2 size={16} className="text-brand-primary" aria-hidden="true" />}
            {t.text}
          </div>
        ))}
      </div>
    </>
  );
}
