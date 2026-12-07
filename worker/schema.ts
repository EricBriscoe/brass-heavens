/** Validation for the playtest API. Pure: runs in the Worker and in unit tests. */

export const MAX_BODY = 256 * 1024;
export const MAX_RECS = 2000;

export interface Rec { i: string; k: string; at: number; gt: number; d?: unknown }
export interface Batch {
  v: 1;
  player: string;
  session: string;
  build: string;
  name?: string;
  device?: Record<string, string | number | boolean>;
  recs: Rec[];
}

const isObj = (x: unknown): x is Record<string, unknown> => typeof x === 'object' && x !== null && !Array.isArray(x);
const isId = (x: unknown): x is string => typeof x === 'string' && x.length >= 1 && x.length <= 64 && /^[\w.:-]+$/.test(x);
const isNum = (x: unknown): x is number => typeof x === 'number' && Number.isFinite(x);
const KIND = /^[a-z][a-zA-Z]{0,23}$/;

function parseRec(x: unknown): Rec | null {
  if (!isObj(x) || !isId(x.i) || typeof x.k !== 'string' || !KIND.test(x.k) || !isNum(x.at) || !isNum(x.gt)) return null;
  return { i: x.i, k: x.k, at: Math.round(x.at), gt: x.gt, d: x.d };
}

function parseDevice(x: unknown): Batch['device'] {
  if (!isObj(x)) return undefined;
  const out: Record<string, string | number | boolean> = {};
  for (const [k, v] of Object.entries(x).slice(0, 12)) {
    if (!/^\w{1,16}$/.test(k)) continue;
    if (typeof v === 'boolean' || isNum(v)) out[k] = v;
    else if (typeof v === 'string') out[k] = v.slice(0, 40);
  }
  return out;
}

export type Parsed = { ok: true; batch: Batch } | { ok: false; error: string };

export function parseBatch(body: string): Parsed {
  if (body.length > MAX_BODY) return { ok: false, error: 'too large' };
  let x: unknown;
  try {
    x = JSON.parse(body);
  } catch {
    return { ok: false, error: 'not JSON' };
  }
  if (!isObj(x) || x.v !== 1) return { ok: false, error: 'bad version' };
  if (!isId(x.player) || !isId(x.session)) return { ok: false, error: 'bad ids' };
  if (!Array.isArray(x.recs) || x.recs.length > MAX_RECS) return { ok: false, error: 'bad records' };
  const recs = x.recs.map(parseRec).filter((r): r is Rec => r !== null);
  const name = typeof x.name === 'string' ? x.name.trim().slice(0, 40) : undefined;
  return {
    ok: true,
    batch: {
      v: 1,
      player: x.player,
      session: x.session,
      build: typeof x.build === 'string' ? x.build.slice(0, 40) : '',
      name: name || undefined,
      device: parseDevice(x.device),
      recs,
    },
  };
}

/** Constant-time check of "Authorization: Bearer <token>". */
export function checkAdmin(req: Request, token: string | undefined): boolean {
  if (!token) return false;
  const h = req.headers.get('authorization') ?? '';
  if (!h.startsWith('Bearer ')) return false;
  const given = new TextEncoder().encode(h.slice(7));
  const want = new TextEncoder().encode(token);
  let diff = given.length ^ want.length;
  for (let i = 0; i < want.length; i++) diff |= want[i] ^ (given[i] ?? 0);
  return diff === 0;
}
