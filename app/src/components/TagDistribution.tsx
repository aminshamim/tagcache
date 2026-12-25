import { useMemo } from 'react';
import { Link } from 'react-router-dom';
import { useKeys } from '../store/ui';

/** Tag cloud: the more keys carry a tag, the bigger it is. */
export function TagDistribution() {
  const { data, isLoading, error, refetch } = useKeys();
  const cloud = useMemo(() => {
    const counts = new Map<string, number>();
    for (const k of data ?? []) for (const t of k.tags) counts.set(t, (counts.get(t) ?? 0) + 1);
    return [...counts].sort((a, b) => b[1] - a[1]).slice(0, 60);
  }, [data]);
  if (isLoading) return <div className="text-sm text-gray-500">Loading tags…</div>;
  if (error) return <div className="text-sm text-red-400">Could not load tags. <button onClick={() => refetch()} className="underline">Try again</button></div>;
  if (cloud.length === 0) return <div className="text-sm text-gray-500">No tags yet.</div>;
  const max = cloud[0][1], min = cloud[cloud.length - 1][1];
  return (
    <div className="flex flex-wrap gap-x-4 gap-y-2 items-baseline">
      {cloud.map(([tag, count]) => {
        const s = max === min ? 0.5 : (count - min) / (max - min);
        return (
          <Link key={tag} to={`/ui/keys?tag=${encodeURIComponent(tag)}`} title={`${tag}: ${count} ${count === 1 ? 'key' : 'keys'}`}
            className="font-semibold leading-tight hover:underline" style={{ fontSize: 14 + s * 18, color: s > 0.6 ? '#5ee07f' : s > 0.25 ? '#9df0b3' : '#9fb8aa' }}>
            {tag}<span className="text-[11px] font-normal text-gray-400 ml-1">{count}</span>
          </Link>
        );
      })}
    </div>
  );
}
