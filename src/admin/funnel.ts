import { MILESTONES } from '../app/milestones';

export interface FunnelRow {
  id: string;
  label: string;
  target: string;
  botMin: number | null;
  /** Players who reached it. */
  reached: number;
  share: number;
  /** Median play minutes to reach it, over players whose time is known. */
  medianMin: number | null;
}

function median(xs: number[]): number | null {
  if (!xs.length) return null;
  const a = [...xs].sort((x, y) => x - y);
  const m = a.length >> 1;
  return a.length % 2 ? a[m] : (a[m - 1] + a[m]) / 2;
}

/** Milestone funnel from 'milestone' records ({id, play, late?}); `late` ones were reached before recording began. */
export function funnel(players: { id: string }[], rows: { player_id: string; data: string | null }[]): FunnelRow[] {
  const by = new Map<string, Map<string, { play: number; late: boolean }>>();
  for (const r of rows) {
    let d: { id?: unknown; play?: unknown; late?: unknown };
    try {
      d = JSON.parse(r.data ?? 'null') ?? {};
    } catch {
      continue;
    }
    if (typeof d.id !== 'string') continue;
    let m = by.get(d.id);
    if (!m) by.set(d.id, (m = new Map()));
    if (!m.has(r.player_id)) m.set(r.player_id, { play: Number(d.play) || 0, late: !!d.late });
  }
  return MILESTONES.map((ms) => {
    const m = by.get(ms.id) ?? new Map();
    const med = median([...m.values()].filter((x) => !x.late).map((x) => x.play));
    return {
      id: ms.id,
      label: ms.label,
      target: ms.target,
      botMin: ms.botMin,
      reached: m.size,
      share: players.length ? m.size / players.length : 0,
      medianMin: med === null ? null : Math.round((med / 60) * 10) / 10,
    };
  });
}
