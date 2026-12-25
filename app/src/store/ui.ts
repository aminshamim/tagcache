import { create } from 'zustand';
import { QueryClient, useQuery } from '@tanstack/react-query';
import { api, listKeys } from '../api/client';
import { useAuthStore } from './auth';

// One place for what is open on screen (key drawer, key form, confirm dialog, toasts)
// and for the actions that change the cache, so every page behaves the same way.

export const queryClient = new QueryClient();
export const refresh = () => queryClient.invalidateQueries();

export interface KeyDraft { key?: string; value?: string; isJson?: boolean; tags?: string[]; ttl_ms?: number | null; editing?: boolean }
interface Confirm { title: string; body: string; action: string; run: () => Promise<unknown> }
interface Toast { id: number; text: string; bad: boolean }

interface UiState {
  selectedKey: string | null;
  form: KeyDraft | null;
  confirm: Confirm | null;
  toasts: Toast[];
}
export const useUi = create<UiState>(() => ({ selectedKey: null, form: null, confirm: null, toasts: [] }));

export const selectKey = (key: string | null) => useUi.setState({ selectedKey: key });
export const openForm = (draft: KeyDraft | null) => useUi.setState({ form: draft });
export const closeConfirm = () => useUi.setState({ confirm: null });

let toastId = 0;
export function toast(text: string, bad = false) {
  const id = ++toastId;
  useUi.setState(s => ({ toasts: [...s.toasts, { id, text, bad }] }));
  setTimeout(() => useUi.setState(s => ({ toasts: s.toasts.filter(t => t.id !== id) })), bad ? 6000 : 3000);
}
export const errorText = (e: any): string => e?.response?.data?.error || e?.message || 'Something went wrong';

/** Every live key, newest first, refreshed every 5 seconds. Shared by all pages.
 *  ponytail: loads the full key list; page it through POST /search if caches here grow past ~100k keys. */
export function useKeys() {
  const token = useAuthStore(s => s.token);
  return useQuery({ queryKey: ['keys'], queryFn: listKeys, enabled: !!token, refetchInterval: 5000 });
}

const plural = (n: number, word: string) => `${n.toLocaleString()} ${word}${n === 1 ? '' : 's'}`;

export function askDeleteKeys(keys: string[]) {
  if (keys.length === 0) return;
  useUi.setState({ confirm: {
    title: keys.length === 1 ? 'Delete this key?' : `Delete ${plural(keys.length, 'key')}?`,
    body: keys.length === 1 ? `"${keys[0]}" will be removed from the cache. This cannot be undone.` : 'The selected keys will be removed from the cache. This cannot be undone.',
    action: 'Delete',
    run: async () => {
      const r = await api.post('/keys/bulk/delete', { keys });
      if (keys.includes(useUi.getState().selectedKey ?? '')) selectKey(null);
      toast(`Deleted ${plural(r.data?.count ?? keys.length, 'key')}`);
    },
  } });
}

export function askClearTag(tag: string, count: number) {
  useUi.setState({ confirm: {
    title: `Clear the tag "${tag}"?`,
    body: `${plural(count, 'key')} with this tag will be removed from the cache. Keys without it stay. This cannot be undone.`,
    action: `Delete ${plural(count, 'key')}`,
    run: async () => {
      const r = await api.post('/invalidate/tags', { tags: [tag], mode: 'any' });
      selectKey(null);
      toast(`Cleared "${tag}": ${plural(r.data?.count ?? count, 'key')} removed`);
    },
  } });
}

export function askFlushAll(count: number) {
  useUi.setState({ confirm: {
    title: 'Empty the whole cache?',
    body: `All ${plural(count, 'key')} will be removed. Applications using this cache will have to rebuild their data. This cannot be undone.`,
    action: 'Empty the cache',
    run: async () => {
      const r = await api.post('/flush');
      selectKey(null);
      toast(`Cache emptied: ${plural(r.data?.count ?? count, 'key')} removed`);
    },
  } });
}
