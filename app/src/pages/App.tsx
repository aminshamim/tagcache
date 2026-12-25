import { Routes, Route, NavLink, Navigate, useNavigate } from 'react-router-dom';
import { useEffect, useState } from 'react';
import { Activity, KeyRound, LayoutDashboard, LogOut, Plus, Settings, Tags } from 'lucide-react';
import { api, setAuthToken } from '../api/client';
import { useAuthStore } from '../store/auth';
import { useUi, useKeys, openForm, selectKey, closeConfirm } from '../store/ui';
import KeysPage from './KeysPage';
import TagsPage from './TagsPage';
import EventsPage from './EventsPage';
import DashboardPage from './DashboardPage';
import SettingsPage from './SettingsPage';
import { KeyDrawer } from '../components/KeyDrawer';
import { KeyForm } from '../components/KeyForm';
import { Overlays } from '../components/Overlays';

export default function App() {
  const { token, login, logout, username } = useAuthStore();
  const [u, setU] = useState('');
  const [p, setP] = useState('');
  const [err, setErr] = useState<string | null>(null);
  const navigate = useNavigate();
  const keys = useKeys();

  async function doLogin(e?: React.FormEvent) {
    e?.preventDefault(); setErr(null);
    try {
      const basic = btoa(`${u}:${p}`);
      const resp = await api.post('/auth/login', { username: u, password: p }, { headers: { Authorization: `Basic ${basic}` } });
      setAuthToken(resp.data.token);
      login(u, resp.data.token);
    } catch (e: any) { setErr(e?.response?.status === 401 ? 'Wrong username or password.' : e?.response?.data?.error || e.message); }
  }

  function doLogout() { setAuthToken(null); selectKey(null); openForm(null); logout(); }

  // Shortcuts: "/" jumps to key search, "n" adds a key, Esc closes whatever is on top. Never while typing.
  useEffect(() => {
    function onKey(e: KeyboardEvent) {
      const ui = useUi.getState();
      if (e.key === 'Escape') {
        if (ui.confirm) closeConfirm(); else if (ui.form) openForm(null); else if (ui.selectedKey) selectKey(null);
        return;
      }
      const el = e.target as HTMLElement;
      if (e.metaKey || e.ctrlKey || e.altKey || el.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName)) return;
      if (ui.confirm || ui.form || !useAuthStore.getState().token) return;
      if (e.key === '/') { e.preventDefault(); selectKey(null); navigate('/ui/keys'); setTimeout(() => document.getElementById('key-search')?.focus(), 0); }
      if (e.key === 'n') { e.preventDefault(); openForm({}); }
    }
    window.addEventListener('keydown', onKey); return () => window.removeEventListener('keydown', onKey);
  }, [navigate]);

  // Sync persisted token to API client on load/changes
  useEffect(() => { if (token) { setAuthToken(token); } }, [token]);

  if (!token) {
    return (
      <div className="h-full flex items-center justify-center p-4">
        <form onSubmit={doLogin} className="dashboard-card shadow-glow p-8 w-full max-w-sm space-y-5">
          <div>
            <img src="/logo.png" alt="" className="w-14 h-14 object-contain mb-5" />
            <span className="pill">Admin panel</span>
            <h1 className="text-4xl font-bold text-ink mt-4 leading-tight">Tag<span className="text-brand-primary">Cache</span></h1>
            <p className="text-sm text-gray-500 mt-2">Sign in with the server's username and password.</p>
          </div>
          <div>
            <label htmlFor="login-user" className="eyebrow block mb-2">Username</label>
            <input id="login-user" autoComplete="username" className="w-full border rounded-lg px-4 py-2.5" value={u} onChange={e => setU(e.target.value)} />
          </div>
          <div>
            <label htmlFor="login-pass" className="eyebrow block mb-2">Password</label>
            <input id="login-pass" type="password" autoComplete="current-password" className="w-full border rounded-lg px-4 py-2.5" value={p} onChange={e => setP(e.target.value)} />
          </div>
          {err && <div role="alert" className="text-red-400 text-sm bg-red-50 border border-red-100 rounded-lg p-3">{err}</div>}
          <button type="submit" className="btn btn-primary w-full justify-center py-3">Sign In</button>
        </form>
      </div>
    );
  }

  const tagCount = new Set((keys.data ?? []).flatMap(k => k.tags)).size;
  const navItems = [
    { to: '/', label: 'Overview', icon: LayoutDashboard, end: true },
    { to: '/ui/keys', label: 'Keys', icon: KeyRound, count: keys.data?.length },
    { to: '/ui/tags', label: 'Tags', icon: Tags, count: keys.data ? tagCount : undefined },
    { to: '/ui/events', label: 'Activity', icon: Activity },
    { to: '/ui/settings', label: 'Settings', icon: Settings },
  ];

  return (
    <div className="flex h-full">
      <aside className="w-16 lg:w-60 shrink-0 flex flex-col gap-1 p-3 border-r border-line bg-page/80">
        <NavLink to="/" className="flex items-center gap-3 px-1 lg:px-2 py-2 mb-3" aria-label="TagCache overview">
          <img src="/logo.png" alt="" className="w-9 h-9 object-contain" />
          <span className="hidden lg:block font-display text-xl font-bold text-ink">Tag<span className="text-brand-primary">Cache</span></span>
        </NavLink>
        <button onClick={() => openForm({})} title="Add key (n)" className="btn btn-primary justify-center mb-3 !px-0 lg:!px-4">
          <Plus size={16} /><span className="hidden lg:inline">Add key</span>
        </button>
        <nav className="flex flex-col gap-1" aria-label="Main">
          {navItems.map(({ to, label, icon: Icon, end, count }) => (
            <NavLink key={to} to={to} end={end} title={label}
              className={({ isActive }) => `flex items-center justify-center lg:justify-start gap-3 rounded-lg border px-3 py-2.5 text-sm font-medium transition-colors ${isActive ? 'bg-brand-primary/10 border-brand-primary/35 text-brand-primary' : 'border-transparent text-gray-600 hover:text-ink hover:bg-white/5'}`}>
              <Icon size={18} aria-hidden="true" />
              <span className="hidden lg:inline flex-1">{label}</span>
              {count !== undefined && <span className="hidden lg:inline text-xs text-gray-500 tabular-nums">{count.toLocaleString()}</span>}
            </NavLink>
          ))}
        </nav>
        <div className="mt-auto pt-3 border-t border-line flex flex-col gap-2">
          <div className="hidden lg:flex items-center gap-2 px-2 text-xs text-gray-500" role="status">
            <span className={`w-2 h-2 rounded-full ${keys.isError ? 'bg-red-400' : 'bg-brand-primary'}`} />
            {keys.isError ? 'Server not reachable' : 'Connected · updates every 5s'}
          </div>
          <div className="flex items-center justify-center lg:justify-between gap-2 lg:px-2">
            <span className="hidden lg:block text-sm text-ink truncate" title="Signed in as">{username ?? 'admin'}</span>
            <button onClick={doLogout} title="Sign out" aria-label="Sign out" className="btn btn-secondary !px-2.5 text-xs"><LogOut size={15} /><span className="hidden lg:inline">Sign out</span></button>
          </div>
        </div>
      </aside>

      <main className="flex-1 min-w-0 overflow-auto">
        <div className="max-w-6xl mx-auto p-6 lg:p-8">
          <Routes>
            <Route path="/" element={<DashboardPage />} />
            <Route path="/ui/keys" element={<KeysPage />} />
            <Route path="/ui/tags" element={<TagsPage />} />
            <Route path="/ui/events" element={<EventsPage />} />
            <Route path="/ui/settings" element={<SettingsPage />} />
            {/* Old addresses */}
            <Route path="/ui/search" element={<Navigate to="/ui/keys" replace />} />
            <Route path="/ui/put" element={<Navigate to="/ui/keys?new=1" replace />} />
            <Route path="*" element={<Navigate to="/" replace />} />
          </Routes>
        </div>
      </main>

      <KeyDrawer />
      <KeyForm />
      <Overlays />
    </div>
  );
}
