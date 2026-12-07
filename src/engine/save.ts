import Decimal from 'break_infinity.js';
import LZString from 'lz-string';
import { type GameState, newGame, SAVE_VERSION } from './state';
import { ECON } from './content/economy';

const PREFIX = 'BH1:';

/** Each entry upgrades a raw save from version i+1 to i+2. */
const MIGRATIONS: ((raw: any) => void)[] = [];

export function serialize(s: GameState): string {
  const o: any = { ...s, events: undefined, lumen: s.lumen.toString(), lumenNight: s.lumenNight.toString(), stats: { ...s.stats, lumenTotal: s.stats.lumenTotal.toString() } };
  return JSON.stringify(o, (_k, v) => (typeof v === 'number' && !Number.isFinite(v) ? { $n: String(v) } : v));
}

function isObj(x: unknown): x is Record<string, any> {
  return typeof x === 'object' && x !== null && !Array.isArray(x);
}

/** Copy known keys from raw onto base, recursively for plain objects. */
function merge(base: any, raw: any): any {
  if (!isObj(raw)) return base;
  for (const k of Object.keys(raw)) {
    const v = raw[k];
    if (isObj(base[k]) && isObj(v) && !(base[k] instanceof Decimal)) base[k] = { ...base[k], ...v };
    else base[k] = v;
  }
  return base;
}

function dec(v: unknown, what: string): Decimal {
  if (typeof v !== 'string' && typeof v !== 'number') throw new Error(`Save is damaged: ${what}`);
  const d = new Decimal(v);
  if (Number.isNaN(d.mantissa) || Number.isNaN(d.exponent)) throw new Error(`Save is damaged: ${what}`);
  return d;
}

export function deserialize(str: string): GameState {
  const raw = JSON.parse(str, (_k, v) => (isObj(v) && typeof v.$n === 'string' && Object.keys(v).length === 1 ? Number(v.$n) : v));
  if (!isObj(raw) || typeof raw.version !== 'number') throw new Error('Not a Brass Heavens save.');
  if (raw.version > SAVE_VERSION) throw new Error('This save comes from a newer version of the game.');
  for (let v = raw.version; v < SAVE_VERSION; v++) MIGRATIONS[v - 1](raw);
  for (const k of ['lumen', 'halls', 'works', 'codex', 'stats', 'seed'])
    if (!(k in raw)) throw new Error(`Save is damaged: missing ${k}`);
  if (!Array.isArray(raw.halls) || raw.halls.length !== 4 || raw.halls.some((h: any) => !Array.isArray(h?.spheres) || h.spheres.length !== 10))
    throw new Error('Save is damaged: halls');
  // Gear trains are filled out to the depth below, so a crafted depth must not run away.
  const depth = raw.works?.depth;
  if (depth !== undefined && !(Number.isInteger(depth) && depth >= 1 && depth < ECON.depthCosts.length))
    throw new Error('Save is damaged: works');
  const s = newGame(raw.seed);
  merge(s, raw);
  s.version = SAVE_VERSION;
  s.lumen = dec(raw.lumen, 'lumen');
  s.lumenNight = dec(raw.lumenNight ?? 0, 'lumenNight');
  s.stats.lumenTotal = dec(raw.stats?.lumenTotal ?? 0, 'lumenTotal');
  s.events = [];
  for (const h of s.halls)
    for (const sp of h.spheres) {
      if (!Array.isArray(sp.gears) || !Array.isArray(sp.draftGears) || typeof sp.massLevel !== 'number') throw new Error('Save is damaged: spheres');
      while (sp.gears.length < s.works.depth) sp.gears.push(1);
      while (sp.draftGears.length < s.works.depth) sp.draftGears.push(1);
    }
  return s;
}

export function exportString(s: GameState): string {
  return PREFIX + LZString.compressToBase64(serialize(s));
}

export function importString(str: string): GameState {
  const t = str.trim();
  if (!t.startsWith(PREFIX)) throw new Error('That is not a Brass Heavens save string.');
  const json = LZString.decompressFromBase64(t.slice(PREFIX.length));
  if (!json) throw new Error('That save string is damaged.');
  return deserialize(json);
}
