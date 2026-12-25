import { useEffect, useState, useRef } from 'react';
import { api } from '../api/client';
import { useAuthStore } from '../store/auth';
import { TagDistribution } from '../components/TagDistribution';
import { CpuGauge } from '../components/CpuGauge';
import { MemoryGauge } from '../components/MemoryGauge';
import { Link } from 'react-router-dom';
import { useQuery } from '@tanstack/react-query';
import { useKeys, selectKey, openForm } from '../store/ui';
import { formatBytes, formatDuration, timeAgo } from '../utils/format';

interface Stats { hits:number; misses:number; puts:number; invalidations:number; hit_ratio:number; items?:number; bytes?:number; tags?:number; evictions?:number; used_memory?:number; max_memory?:number; shard_count?:number; shard_items?:number[]; shard_bytes?:number[] }

interface ClusterNodeInfo { name: string; host: string; http_port: number; redis_port: number; slots: [number, number]; self: boolean; up: boolean; items: number | null; used_memory: number | null }

/** The nodes of the cluster and how each is doing. Renders nothing on a single server. */
function ClusterNodes() {
  const { data } = useQuery({ queryKey: ['cluster'], queryFn: async () => (await api.get('/cluster')).data as { enabled: boolean; nodes: ClusterNodeInfo[] }, refetchInterval: 5000 });
  if (!data?.enabled) return null;
  const down = data.nodes.filter(n => !n.up).length;
  return (
    <div className="dashboard-card p-6">
      <div className="flex items-baseline justify-between mb-4">
        <h2 className="text-lg font-semibold text-gray-800">Cluster <span className="text-xs font-normal text-gray-500">· {data.nodes.length} nodes sharing the keys; the figures above are totals</span></h2>
        <span className={`text-sm ${down ? 'text-red-400' : 'text-brand-primary'}`}>{down ? `${down} not answering` : 'All nodes answering'}</span>
      </div>
      <table className="w-full text-sm">
        <thead><tr className="text-left text-xs uppercase tracking-wider text-gray-500"><th className="pb-2 font-medium">Node</th><th className="pb-2 font-medium">Address</th><th className="pb-2 font-medium">Status</th><th className="pb-2 font-medium text-right">Keys</th><th className="pb-2 font-medium text-right">Data stored</th><th className="pb-2 font-medium text-right">Share of keyspace</th></tr></thead>
        <tbody className="divide-y divide-line">
          {data.nodes.map(n => (
            <tr key={n.name}>
              <td className="py-2 font-mono text-ink">{n.name}{n.self && <span className="ml-2 font-sans text-xs text-gray-500">this node</span>}</td>
              <td className="py-2 font-mono text-gray-500">{n.host}:{n.http_port}</td>
              <td className={`py-2 ${n.up ? 'text-brand-primary' : 'text-red-400'}`}>{n.up ? 'Up' : 'Not answering'}</td>
              <td className="py-2 text-right tabular-nums text-ink">{n.items?.toLocaleString() ?? '–'}</td>
              <td className="py-2 text-right tabular-nums text-ink">{n.used_memory != null ? formatBytes(n.used_memory) : '–'}</td>
              <td className="py-2 text-right tabular-nums text-gray-500" title={`Hash slots ${n.slots[0]}–${n.slots[1]}`}>{(((n.slots[1] - n.slots[0] + 1) / 16384) * 100).toFixed(1)}%</td>
            </tr>
          ))}
        </tbody>
      </table>
      {down > 0 && <p className="text-xs text-gray-500 mt-3">Keys owned by a node that is not answering are unavailable until it is back. Tag invalidation still runs on the others.</p>}
    </div>
  );
}

export default function DashboardPage() {
  const [stats,setStats] = useState<Stats|null>(null);
  const [err,setErr] = useState<string|null>(null);
  const prevStatsRef = useRef<Stats|null>(null);
  
  const token = useAuthStore(s=>s.token);
  const recent = (useKeys().data ?? []).slice(0, 6);
  useEffect(()=>{
    let active=true;
    const fetchStats=async()=>{
      try {
        const r=await api.get('/stats');
        let data = r.data as any;
        // Backward compatibility: older server versions may omit extended fields (items/bytes/tags)
        if((data && typeof data==='object') && (data.hits!==undefined) && (data.tags===undefined) && token){
          try {
            const sr = await api.post('/search', { limit: 1000 });
            const keys: any[] = sr.data?.keys || [];
            const tagSet = new Set<string>();
            for(const k of keys){
              if(Array.isArray(k.tags)) for(const t of k.tags) tagSet.add(t);
            }
            data = { ...data, tags: tagSet.size };
          } catch(_) { /* ignore fallback errors */ }
        }
        if(active) {
          setStats(data);
        }
      } catch(e:any){ if(active) setErr(e.message); }
    };
    fetchStats();
    const id=setInterval(fetchStats,4000);
    return ()=>{active=false;clearInterval(id);};
  },[token]);

  // History for line chart (derive from memSeries + stats samples)
  const [history,setHistory] = useState<{ts:number; hits:number; misses:number; puts:number; invalidations:number; items:number; bytes:number; hit_ratio:number}[]>([]);
  useEffect(()=>{
    if(stats){
      setHistory(h=>[...h,{ts:Date.now(), hits:stats.hits, misses:stats.misses, puts:stats.puts, invalidations:stats.invalidations, items:stats.items||0, bytes:stats.bytes||0, hit_ratio:stats.hit_ratio }].slice(-90));
    }
  },[stats]);
  const prevStats = prevStatsRef.current; // snapshot before updating ref below
  useEffect(()=>{ prevStatsRef.current = stats; },[stats]);

  function RatesChart(){
    if(history.length<2) return <div className="h-48 flex items-center justify-center text-sm text-gray-500">Waiting for a few seconds of activity…</div>;
    const w=720, h=160, pad=6;
    const recent = history;
    // compute per-second rates
    const points = recent.map((p,i)=>{
      if(i===0) return {ts:p.ts, hit_r:0, miss_r:0, put_r:0, inv_r:0, ratio:p.hit_ratio};
      const prev = recent[i-1];
      const dt = (p.ts - prev.ts)/1000 || 1;
      return {
        ts:p.ts,
        hit_r:(p.hits - prev.hits)/dt,
        miss_r:(p.misses - prev.misses)/dt,
        put_r:(p.puts - prev.puts)/dt,
        inv_r:(p.invalidations - prev.invalidations)/dt,
        ratio:p.hit_ratio
      };
    }).slice(1); // drop first zero diff
    const maxRate = Math.max(1, ...points.map(p=>p.hit_r), ...points.map(p=>p.miss_r), ...points.map(p=>p.put_r), ...points.map(p=>p.inv_r));
    const minTs = points[0].ts; const maxTs = points[points.length-1].ts; const span = maxTs-minTs || 1;
    const toXY = (p:any, field:string)=>{
      const x = ((p.ts - minTs)/span)*(w-2*pad)+pad;
      const y = h - ((p[field])/maxRate)*(h-2*pad) - pad;
      return {x,y};
    };
    const buildPath = (field:string)=> points.map((p,i)=>{
      const {x,y}=toXY(p,field); return `${i===0?'M':'L'}${x.toFixed(1)},${y.toFixed(1)}`; }).join(' ');
    const paths = {
      hits: buildPath('hit_r'),
      misses: buildPath('miss_r'),
      puts: buildPath('put_r'),
      inv: buildPath('inv_r')
    };
    const gridLines = 4;
    // Histogram config
    const barH = 64; // height of histogram section
    const barGap = 2;
    const barAreaWidth = w - 2*pad;
    const barCount = points.length;
    const barWidth = Math.max(2, (barAreaWidth / barCount) - barGap);
    const totals = points.map(p=> p.hit_r + p.miss_r + p.put_r + p.inv_r);
    const maxTotal = Math.max(1, ...totals);
    return (
      <div className="relative">
        <svg viewBox={`0 0 ${w} ${h + barH + 30}`} className="w-full" style={{height: 'calc(12rem + 70px)'}}>
          {/* Line chart area */}
          <g>
            {Array.from({length:gridLines+1}).map((_,i)=>{
              const y = (i/gridLines)*h; return <line key={i} x1={0} x2={w} y1={y} y2={y} stroke="rgba(255,255,255,0.06)" strokeWidth={1}/>; })}
            <path d={paths.hits} stroke="#5ee07f" fill="none" strokeWidth={2} />
            <path d={paths.misses} stroke="#f87171" fill="none" strokeWidth={2} />
            <path d={paths.puts} stroke="#e08bf7" fill="none" strokeWidth={2} />
            <path d={paths.inv} stroke="#f2c14e" fill="none" strokeWidth={2} strokeDasharray="4 4" />
          </g>
          {/* Histogram area */}
          <g transform={`translate(0,${h+20})`}>
            <rect x={0} y={0} width={w} height={barH} fill="#0a1913" />
            {points.map((p,i)=>{
              const total = totals[i];
              const x = pad + i*(barWidth+barGap);
              const scale = total/maxTotal;
              const fullHeight = scale * (barH-4);
              let yCursor = barH-2;
              const seg = (val:number,color:string)=>{
                if(total <= 0 || fullHeight <= 0) return null;
                const hSeg = total > 0 ? (val/total)*fullHeight : 0;
                if(!isFinite(hSeg) || hSeg <= 0) return null;
                yCursor -= hSeg;
                return <rect key={color} x={x} y={yCursor} width={barWidth} height={hSeg} fill={color} rx={1} />;
              };
              const segments = [
                seg(p.hit_r,'#5ee07f'),
                seg(p.miss_r,'#f87171'),
                seg(p.put_r,'#e08bf7'),
                seg(p.inv_r,'#f2c14e')
              ].filter(Boolean);
              if(segments.length===0){
                // draw a minimal placeholder bar to indicate time slot with zero ops
                return <rect key={p.ts} x={x} y={barH-5} width={barWidth} height={3} fill="rgba(255,255,255,0.08)" rx={1} />;
              }
              return <g key={p.ts}>{segments}</g>;
            })}
            {/* axis line */}
            <line x1={0} x2={w} y1={barH-1} y2={barH-1} stroke="rgba(255,255,255,0.08)" />
            <text x={pad} y={12} fontSize={10} fill="#9fb8aa">ops/sec histogram (stacked)</text>
            <text x={w-pad} y={12} fontSize={10} textAnchor="end" fill="#9fb8aa">max {maxTotal.toFixed(1)}/s</text>
          </g>
        </svg>
        <div className="flex flex-wrap gap-4 mt-2 text-xs text-gray-600">
          <span className="flex items-center gap-1"><span className="w-2 h-2 rounded-full bg-[#5ee07f]"></span>hits</span>
          <span className="flex items-center gap-1"><span className="w-2 h-2 rounded-full bg-[#f87171]"></span>misses</span>
          <span className="flex items-center gap-1"><span className="w-2 h-2 rounded-full bg-[#e08bf7]"></span>writes</span>
          <span className="flex items-center gap-1"><span className="w-2 h-2 rounded-full bg-[#f2c14e]"></span>invalidations</span>
          <span className="ml-auto text-gray-500">max line {maxRate.toFixed(1)}/s</span>
        </div>
      </div>
    );
  }

  const tile = (label: string, value: React.ReactNode, note: React.ReactNode) => (
    <div className="p-5">
      <div className="eyebrow">{label}</div>
      <div className="font-display text-4xl font-bold text-brand-primary mt-2 tabular-nums">{value}</div>
      <div className="text-xs text-gray-500 mt-1.5">{note}</div>
    </div>
  );
  const reads = stats ? stats.hits + stats.misses : 0;

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-3xl font-bold text-ink">Overview</h1>
        <p className="text-sm text-gray-500 mt-1">How the cache is doing right now. Numbers update every few seconds.</p>
      </div>
      {err && <div role="alert" className="text-red-400 text-sm bg-red-50 border border-red-100 rounded-lg p-3">Could not load statistics: {err}</div>}

      <div className="dashboard-card grid grid-cols-2 lg:grid-cols-4 divide-x divide-y lg:divide-y-0 divide-line">
        {tile('Hit rate', stats ? (reads ? (stats.hit_ratio * 100).toFixed(1) + '%' : '—') : '…',
          reads ? <>{stats!.hits.toLocaleString()} of {reads.toLocaleString()} reads found their key</> : 'No reads yet')}
        {tile('Keys', stats?.items?.toLocaleString() ?? '…', <Link to="/ui/keys" className="text-brand-primary hover:underline">Browse keys →</Link>)}
        {tile('Tags', stats?.tags?.toLocaleString() ?? '…', <Link to="/ui/tags" className="text-brand-primary hover:underline">Manage tags →</Link>)}
        {tile('Data stored', stats ? formatBytes(stats.used_memory ?? stats.bytes ?? 0) : '…', stats?.max_memory
          ? <>of a {formatBytes(stats.max_memory)} limit · {(stats.evictions ?? 0).toLocaleString()} keys removed to make room · <Link to="/ui/settings" className="text-brand-primary hover:underline">change</Link></>
          : <>No memory limit · <Link to="/ui/settings" className="text-brand-primary hover:underline">set one</Link></>)}
      </div>

      <ClusterNodes />

      <div className="dashboard-card p-6">
        <div className="flex items-center justify-between mb-4">
          <h2 className="text-lg font-semibold text-gray-800">Requests per second</h2>
          <span className="text-xs text-gray-500">{history.length > 1 ? `last ${Math.max(1, Math.round(history.length * 4 / 60))} min` : 'live'}</span>
        </div>
        <RatesChart />
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-4 gap-6">
        <div className="lg:col-span-2 dashboard-card p-6">
          <div className="flex items-center justify-between mb-3">
            <h2 className="text-lg font-semibold text-gray-800">Recently added</h2>
            <Link to="/ui/keys" className="text-xs text-brand-primary hover:underline">View all keys →</Link>
          </div>
          {recent.length === 0 ? <div className="text-sm text-gray-500 py-6">No keys yet. <button className="text-brand-primary hover:underline" onClick={() => openForm({})}>Add one</button> to try it out.</div> : (
            <ul>
              {recent.map(k => (
                <li key={k.key}>
                  <button onClick={() => selectKey(k.key)} className="w-full flex items-center gap-3 py-2 px-2 -mx-2 rounded-lg text-left text-sm hover:bg-white/5">
                    <span className="font-mono text-ink truncate flex-1" title={k.key}>{k.key}</span>
                    <span className="text-xs text-gray-500 whitespace-nowrap">{k.ttl === null ? 'never expires' : `expires in ${formatDuration(k.ttl)}`}</span>
                    <span className="text-xs text-gray-400 whitespace-nowrap w-16 text-right">{timeAgo(k.created_ms)}</span>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </div>
        <div className="dashboard-card p-6 flex flex-col">
          <MemoryGauge />
        </div>
        <div className="dashboard-card p-6 flex flex-col">
          <CpuGauge />
        </div>
      </div>

      <div className="dashboard-card p-6">
        <h2 className="text-lg font-semibold text-gray-800">Most used tags</h2>
        <p className="text-xs text-gray-500 mb-4">Bigger means more keys. Click a tag to see its keys.</p>
        <TagDistribution />
      </div>

      {stats?.shard_count && stats.shard_items && stats.shard_bytes && (
        <div className="dashboard-card p-6">
          <div className="flex items-center justify-between mb-4">
            <h2 className="text-lg font-semibold text-gray-800">Shards <span className="text-xs font-normal text-gray-500">· how keys are spread across internal partitions</span></h2>
            <span className="text-xs text-gray-500">{stats.shard_count} shards</span>
          </div>
          {(()=>{
            // Precompute maxima for dynamic color scaling
            const maxShardItems = Math.max(...stats.shard_items!);
            const maxShardBytes = Math.max(...stats.shard_bytes!);
            function loadColor(load:number,max:number){
              if(max<=0) return '#9fb8aa';
              const r = Math.min(1, load/max);
              // Map load 0..1 to hue 140 (green) -> 25 (orange) -> 0 (red) for heavy
              const hue = r < 0.5 ? 140 - (r*2)*(140-80) : 80 - ((r-0.5)*2*55); // two‑segment curve
              const sat = 70 + r*20; // 70%..90%
              const light = 55 - r*15; // 55%..40%
              return `hsl(${Math.round(hue)}deg ${sat.toFixed(1)}% ${light.toFixed(1)}%)`;
            }
            return null; // just defining helpers in closure scope for the table below
          })()}
          <div className="overflow-x-auto">
            <table className="w-full text-xs">
              <thead>
                <tr className="text-left text-gray-500 border-b"><th className="py-2 pr-4">Shard</th><th className="py-2 pr-4">Items</th><th className="py-2 pr-4">Bytes</th><th className="py-2 pr-4">% Items</th><th className="py-2 pr-4">% Bytes</th></tr>
              </thead>
              <tbody>
                {(()=>{
                  const maxShardItems = Math.max(...stats.shard_items!);
                  const maxShardBytes = Math.max(...stats.shard_bytes!);
                  function loadColor(load:number,max:number){
                    if(max<=0) return '#9fb8aa';
                    const r = Math.min(1, load/max);
                    const hue = 140 - r*140; // 140 (green) -> 0 (red)
                    const sat = 65 + r*25; // 65%..90%
                    const light = 52 - r*20; // 52%..32%
                    return `hsl(${hue.toFixed(0)}deg ${sat.toFixed(1)}% ${light.toFixed(1)}%)`;
                  }
                  return stats.shard_items.map((it,i)=>{
                    const bytes = stats.shard_bytes![i];
                    const pctI = stats.items? (it/Math.max(1,stats.items))*100:0;
                    const pctB = stats.bytes? (bytes/Math.max(1,stats.bytes))*100:0;
                    const colorI = loadColor(it, maxShardItems);
                    const colorB = loadColor(bytes, maxShardBytes);
                    const prevIt = prevStats?.shard_items?.[i];
                    const prevBytes = prevStats?.shard_bytes?.[i];
                    const deltaIt = prevIt!==undefined? it - prevIt : 0;
                    const deltaB = prevBytes!==undefined? bytes - prevBytes : 0;
          const deltaBadge = (d:number)=> d===0? null : <span className={`ml-1 inline-block align-middle ${d>0?'text-brand-primary':'text-red-400'}`}>{d>0?'▲':'▼'}</span>;
                    return (
                      <tr key={i} className="border-b last:border-none hover:bg-gray-50 transition-colors">
                        <td className="py-1 pr-4 font-mono">#{i}</td>
            <td className="py-1 pr-4 tabular-nums whitespace-nowrap">{it}{deltaBadge(deltaIt)}</td>
            <td className="py-1 pr-4 tabular-nums whitespace-nowrap">{(bytes/1024).toFixed(1)} KB{deltaBadge(deltaB)}</td>
                        <td className="py-1 pr-4">
                          <div className="w-24 h-2 bg-gray-200 rounded overflow-hidden">
                            <div className="h-full transition-all duration-500" style={{width:pctI+'%', background:colorI}} />
                          </div>
                        </td>
                        <td className="py-1 pr-4">
                          <div className="w-24 h-2 bg-gray-200 rounded overflow-hidden">
                            <div className="h-full transition-all duration-500" style={{width:pctB+'%', background:colorB}} />
                          </div>
                        </td>
                      </tr>
                    );
                  });
                })()}
              </tbody>
            </table>
          </div>
        </div>
      )}
    </div>
  );
}