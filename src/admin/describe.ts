import { SPHERES } from '../engine/content/spheres';
import { HALLS } from '../engine/content/halls';
import { MILESTONES } from '../app/milestones';

type D = Record<string, unknown>;
const sphere = (h: unknown, i: unknown) => `${HALLS[Number(h)]?.name ?? `Hall ${h}`} ${SPHERES[Number(i)]?.name ?? `sphere ${i}`}`;
const item = (x: unknown): string => {
  const it = (x ?? {}) as D;
  switch (it.kind) {
    case 'sphere': return `${sphere(it.hall, it.sphere)} sphere`;
    case 'mass': return `${sphere(it.hall, it.sphere)} mass`;
    default: return [it.kind, it.id ?? ''].join(' ').trim();
  }
};

/** One line, in words, for a logged record. Player-supplied text is shown as text, never as markup. */
export function describe(kind: string, data: string | null): string {
  let d: D = {};
  try {
    const parsed: unknown = data ? JSON.parse(data) : {};
    if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) return data ?? '';
    d = parsed as D;
  } catch {
    return data ?? '';
  }
  switch (kind) {
    case 'act': {
      const auto = d.src === 'auto' ? ' (automation)' : '';
      switch (d.c) {
        case 'crank': return `Cranked ×${d.n ?? 1}${d.moved !== undefined ? `, moved ${d.moved} beats` : ''}${d.ms ? ` over ${(Number(d.ms) / 1000).toFixed(1)} s` : ''}`;
        case 'buy': return `Bought ${item(d.item)}${auto}`;
        case 'buyMax': return `Bought max ${item(d.item)}${auto}`;
        case 'buyAllMass': return `Bought all mass${auto}`;
        case 'setGear': return `${sphere(d.h, d.i)}: gear slot ${Number(d.slot) + 1} → ${d.p}`;
        case 'setDraftPeriod': return `${sphere(d.h, d.i)}: period → ${d.p}`;
        case 'toggleMount': return `${sphere(d.h, d.i)}: mounted/unmounted`;
        case 'applyPeriods': return `Harmonist tuning for ${HALLS[Number(d.h)]?.name ?? 'a Hall'}: ${(Array.isArray(d.periods) ? d.periods.join(', ') : '')}${auto}`;
        case 'engage': return `Engaged the tuning${auto}`;
        case 'queueEngage': return `${d.on ? 'Queued' : 'Cancelled'} engage at next Grand Conjunction${auto}`;
        case 'resetDraft': return 'Discarded the draft';
        case 'dawn': return `Took Dawn${auto}`;
        case 'startVigil': return `Began the Vigil ${d.id}`;
        case 'buyNode': return `Lit the star ${d.id}`;
        case 'precess': return 'Precessed';
        case 'buyHall': return `Opened ${HALLS[Number(d.h)]?.name ?? 'a Hall'}`;
        case 'buyAxiom': return `Took the Axiom ${d.id}`;
        case 'auto': return `Automation: ${d.key} = ${JSON.stringify(d.value)}`;
        default: return JSON.stringify(d);
      }
    }
    case 'milestone': return `Milestone: ${MILESTONES.find((m) => m.id === d.id)?.label ?? d.id}${d.late ? ' (before recording)' : ''}`;
    case 'ev': return `Event: ${d.t}${d.key ? ` ${d.key}` : ''}${d.id ? ` ${d.id}` : ''}${d.level ? ` → level ${d.level}` : ''}${d.caught !== undefined ? (d.caught ? ' (caught)' : ' (missed)') : ''}`;
    case 'ui': return `UI: ${d.what}${d.tab ? ` ${d.tab}` : ''}${d.key ? ` ${d.key} = ${JSON.stringify(d.value)}` : ''}${d.away ? ` away ${Math.round(Number(d.away) / 60)} min` : ''}`;
    case 'flag': return `Flag: ${d.what}${d.meanMs ? ` (every ${d.meanMs} ms, variation ${(Number(d.cv) * 100).toFixed(1)}%)` : ''}`;
    case 'err': return `Error in ${d.where}: ${d.msg}`;
    case 'session': return `Session started (build ${d.build})`;
    case 'snap': return `Snapshot: ${d.reason}`;
    default: return JSON.stringify(d).slice(0, 200);
  }
}
