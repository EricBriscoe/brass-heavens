// Generates crates/worker/tests/fixtures/worker.json: what the TypeScript Worker does with each request
// (status, body, rate-limit calls, every D1 statement and its bound values) and what the JavaScript
// built-ins it leans on return, for the Rust port to repeat exactly.
// Run: npx vite-node scripts/fixtures/worker.ts
import worker from '../../worker/index';
import { writeFileSync, mkdirSync } from 'node:fs';

let seed = 0xb7a55;
function rand(): number {
  seed |= 0;
  seed = (seed + 0x6d2b79f5) | 0;
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
}
const int = (n: number) => Math.floor(rand() * n);
const pick = <T>(xs: readonly T[]): T => xs[int(xs.length)];
const chance = (p: number) => rand() < p;

// ---- JSON text with the variety JSON.stringify never writes: duplicate keys, number spellings, escapes, white space.

class Entries {
  constructor(public entries: [string, unknown][]) {}
}
/** A number to write in a given spelling ("1.0", "1e400"...), standing for the value JSON.parse reads back. */
class Spelled {
  constructor(public text: string) {}
}

const WS = [' ', '\t', '\n', '\r'];
const ws = () => (chance(0.15) ? Array.from({ length: 1 + int(3) }, () => pick(WS)).join('') : '');

function quote(s: string): string {
  let out = '"';
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    const ch = s[i];
    const hex = (u: number) => '\\u' + (chance(0.5) ? u.toString(16).padStart(4, '0') : u.toString(16).padStart(4, '0').toUpperCase());
    if (ch === '"') out += '\\"';
    else if (ch === '\\') out += '\\\\';
    else if (c < 0x20) out += pick(['\\b', '\\f', '\\n', '\\r', '\\t'].filter((e) => JSON.parse(`"${e}"`) === ch)) ?? hex(c);
    else if (c >= 0xd800 && c <= 0xdfff) {
      const pair = c <= 0xdbff && i + 1 < s.length && s.charCodeAt(i + 1) >= 0xdc00 && s.charCodeAt(i + 1) <= 0xdfff;
      if (pair && chance(0.7)) {
        out += s.slice(i, i + 2);
        i++;
      } else out += hex(c); // lone surrogates must be escaped, or the body would not be well-formed
    } else if (ch === '/' && chance(0.3)) out += '\\/';
    else if (chance(0.08)) out += hex(c);
    else out += ch;
  }
  return out + '"';
}

function ser(v: unknown): string {
  if (v instanceof Spelled) return v.text;
  if (v === null || v === true || v === false) return String(v);
  if (typeof v === 'number') {
    if (Number.isNaN(v)) return 'null';
    if (v === Infinity) return '1e400';
    if (v === -Infinity) return '-1e400';
    if (Object.is(v, -0)) return '-0';
    if (Number.isInteger(v) && Math.abs(v) < 1e15 && chance(0.1)) return pick([`${v}.0`, `${v}e0`, `${v * 10}E-1`, `${v}.000`]);
    return String(v).replace('e+', pick(['e+', 'e', 'E+', 'E']));
  }
  if (typeof v === 'string') return quote(v);
  if (Array.isArray(v)) return '[' + ws() + v.map((x) => ser(x)).join(ws() + ',' + ws()) + ws() + ']';
  const entries = v instanceof Entries ? v.entries : Object.entries(v as object);
  return '{' + ws() + entries.map(([k, x]) => quote(k) + ws() + ':' + ws() + ser(x)).join(ws() + ',' + ws()) + ws() + '}';
}

// ---- Random values.

const CHARS = ['a', 'b', 'Z', '0', '7', '_', '.', ':', '-', ' ', ' ', 'é', 'ß', ' ', ' ', '\u0085', '﻿', '᠎', '　', '\t', '\n', '\u0000', '\u001f', '\u007f', '"', '\\', '/', '🎡', '\ud800', '\udfff', 'x', 'y'];
const rstr = (max: number) => Array.from({ length: int(max + 1) }, () => pick(CHARS)).join('');
const NUMS = [0, -0, 1, -1, 2, 0.1, 0.5, 1.5, 2.5, -2.5, -0.5, 0.49999999999999994, 1e21, 1e20, 1e-6, 1e-7, 123e20, 5e-324, 1.7976931348623157e308, 9007199254740993, 2 ** 53, 1 / 3, 1800000000000, 1800000000000.5, 12.5, Infinity, -Infinity, 4503599627370495.5, 7, 42, 1000000];
const rnum = (): number => (chance(0.6) ? pick(NUMS) : (chance(0.5) ? -1 : 1) * (chance(0.5) ? int(100000) : rand() * 10 ** (int(40) - 20)));
const NUMSTR = [' 12 ', '0x1F', '0X1f', '0b101', '0B2', '0o17', '0x', '-0x10', '+0x10', 'Infinity', '-Infinity', '+Infinity', 'infinity', '1e1000', '.5', '5.', '.', '1_0', ' 12﻿', '\u0085 1', '  3 　', '', '   ', '1e', 'e5', 'abc', '-0', '+5', '--1', '1.5.5', '12px', '0x20000000000003', '0x' + 'f'.repeat(40), '00012', '1E+2', '-.5e-3'];
const numstr = () => (chance(0.7) ? pick(NUMSTR) : String(rnum()));
const KEYS = ['a', 'b', 'c', 'save', 'reason', 'night', 'age', 'play', '0', '1', '2', '10', '01', '4294967294', '4294967295', '-0', '__proto__', 'toString', 'valueOf', 'constructor', 'toJSON', 'k1', 'k2', 'mobile', 'w', 'h', 'browser', 'bad-key', '', 'seventeen_chars__', 'sixteen_chars___'];
const rkey = () => (chance(0.85) ? pick(KEYS) : rstr(4));

function rval(depth = 0): unknown {
  switch (int(depth > 2 ? 5 : 9)) {
    case 0:
      return null;
    case 1:
      return chance(0.5);
    case 2:
      return rnum();
    case 3:
      return rstr(10);
    case 4:
      return numstr();
    case 5:
    case 6:
      return Array.from({ length: int(4) }, () => rval(depth + 1));
    default: {
      const entries: [string, unknown][] = Array.from({ length: int(5) }, () => [rkey(), rval(depth + 1)]);
      if (chance(0.2) && entries.length) entries.push([entries[0][0], rval(depth + 1)]); // a repeated key
      return new Entries(entries);
    }
  }
}

const hex = (n: number) => Array.from({ length: n }, () => '0123456789abcdef'[int(16)]).join('');
const rid = () => (chance(0.9) ? pick(['p-', 's-', 'n.', 'A_z:', '']) + hex(1 + int(16)) : pick(['', 'x'.repeat(65), 'x'.repeat(64), 'a b', 'é', 'a/b', 'a\n', 7, null, ['p']] as unknown[]));
const KINDS = ['act', 'snap', 'snap', 'ui', 'metric', 'err', 'flag', 'milestone', 'a', 'abcdefghijklmnopqrstuvwx', 'abcdefghijklmnopqrstuvwxy', 'Act', 'a1', 'sn ap', 7, ''];

function rsnap(): unknown {
  const entries: [string, unknown][] = [];
  if (chance(0.85)) entries.push(['save', chance(0.85) ? 'BH1:' + rstr(20) : rval(1)]);
  if (chance(0.7)) entries.push(['reason', chance(0.5) ? pick(['start', 'auto', 'prestige', 'a much longer reason than twenty-four characters']) : rval(1)]);
  for (const k of ['night', 'age', 'play']) if (chance(0.7)) entries.push([k, chance(0.4) ? rnum() : chance(0.5) ? numstr() : rval(1)]);
  if (chance(0.1)) entries.push(['toString', 1]);
  for (let i = entries.length - 1; i > 0; i--) {
    const j = int(i + 1);
    [entries[i], entries[j]] = [entries[j], entries[i]];
  }
  return new Entries(entries);
}

function rrec(n: number): unknown {
  if (chance(0.04)) return rval(1);
  const k = pick(KINDS);
  const entries: [string, unknown][] = [];
  if (chance(0.97)) entries.push(['i', chance(0.9) ? `s1.${n}` : rid()]);
  if (chance(0.97)) entries.push(['k', k]);
  if (chance(0.97)) entries.push(['at', chance(0.85) ? 1_800_000_000_000 + int(1e6) + pick([0, 0.5, 0.25, -0.5]) : chance(0.5) ? rnum() : rval(1)]);
  if (chance(0.97)) entries.push(['gt', chance(0.85) ? rand() * 1000 : chance(0.5) ? rnum() : rval(1)]);
  if (chance(0.85)) entries.push(['d', k === 'snap' && chance(0.8) ? rsnap() : rval(0)]);
  if (chance(0.05)) entries.push(['k', pick(KINDS)]);
  return new Entries(entries);
}

function rdevice(): unknown {
  if (chance(0.15)) return rval(1);
  const n = int(16);
  return new Entries(Array.from({ length: n }, () => [rkey(), chance(0.7) ? pick([true, false, rnum(), rstr(50), 'Chrome', 390]) : rval(1)]));
}

function rbatch(): string {
  const entries: [string, unknown][] = [];
  if (chance(0.97)) entries.push(['v', chance(0.92) ? 1 : pick([2, '1', null, true, new Spelled('1.0'), new Spelled('1e0'), new Spelled('10E-1'), 0.9999999999999999])]);
  if (chance(0.97)) entries.push(['player', chance(0.92) ? `p-${hex(16)}` : rid()]);
  if (chance(0.97)) entries.push(['session', chance(0.92) ? `s-${hex(16)}` : rid()]);
  if (chance(0.8)) entries.push(['build', chance(0.8) ? rstr(50) : rval(1)]);
  if (chance(0.5)) entries.push(['name', chance(0.85) ? rstr(50) : rval(1)]);
  if (chance(0.5)) entries.push(['device', rdevice()]);
  if (chance(0.97)) entries.push(['recs', chance(0.95) ? Array.from({ length: int(9) }, (_, n) => rrec(n)) : rval(1)]);
  if (chance(0.1)) entries.push([pick(['v', 'player', 'name', 'recs']), rval(1)]); // a repeated key: the last one wins
  for (let i = entries.length - 1; i > 0; i--) {
    const j = int(i + 1);
    [entries[i], entries[j]] = [entries[j], entries[i]];
  }
  return ws() + ser(new Entries(entries)) + ws();
}

function mutate(text: string): string {
  const ALPHA = ['{', '}', '[', ']', ',', ':', '"', '\\', ' ', '0', '1', '9', 'e', 'E', '+', '-', '.', 't', 'f', 'n', 'u', 'l', 'x', '\t', '\n', '\u0001', '﻿', ' '];
  let s = text;
  for (let m = 1 + int(2); m > 0; m--) {
    const at = int(s.length + 1);
    const op = int(3);
    if (op === 0) s = s.slice(0, at) + s.slice(at + 1);
    else if (op === 1) s = s.slice(0, at) + pick(ALPHA) + s.slice(at);
    else s = s.slice(0, at) + s.slice(at, at + int(6)) + s.slice(at);
  }
  return s;
}

// ---- Running the TypeScript Worker against a recording mock environment.

type Limit = 'block' | 'throw';
interface Case {
  name: string;
  method: string;
  pathname: string;
  headers?: Record<string, string>;
  body?: string | { prefix: string; repeat: string; n: number; suffix: string };
  textThrows?: boolean;
  token?: string;
  limits?: { INGEST_LIMIT?: Limit; INGEST_IP_LIMIT?: Limit; ADMIN_LIMIT?: Limit };
  results?: unknown[];
  first?: unknown;
  dbThrows?: boolean;
  now?: number;
}

const sqls: string[] = [];
const sqlIndex = (sql: string) => (sqls.includes(sql) ? sqls.indexOf(sql) : sqls.push(sql) - 1);
/** FNV-1a over UTF-16 code units: long bound strings travel as their length and hash. */
const fnv = (s: string) => {
  let h = 0xcbf29ce484222325n;
  for (let i = 0; i < s.length; i++) h = ((h ^ BigInt(s.charCodeAt(i))) * 0x100000001b3n) & 0xffffffffffffffffn;
  return h.toString(16).padStart(16, '0');
};
const param = (x: unknown) => {
  if (typeof x === 'string' && x.length > 4096) return ['long', x.length, fnv(x)];
  if (x === null || typeof x === 'string') return x;
  if (typeof x === 'number') return ['n', Object.is(x, -0) ? '-0' : String(x)];
  throw new Error(`bound ${typeof x}`);
};
const bodyText = (b: Case['body']) => (typeof b === 'object' ? b.prefix + b.repeat.repeat(b.n) + b.suffix : (b ?? ''));

async function run(c: Case) {
  const calls: unknown[] = [];
  const results = [...(c.results ?? [])];
  interface Stmt { sql: string; params: unknown[]; bind(...p: unknown[]): Stmt; first(): Promise<unknown> }
  const enc = (s: Stmt) => [sqlIndex(s.sql), s.params.map(param)];
  /** Runs of identical statements travel as { times, stmt }. */
  const runs = (ss: unknown[]) => {
    const out: unknown[] = [];
    for (const st of ss) {
      const last = out[out.length - 1] as { times: number; stmt: unknown } | undefined;
      if (last && JSON.stringify(last.stmt) === JSON.stringify(st)) last.times++;
      else out.push({ times: 1, stmt: st });
    }
    return out.map((r) => ((r as { times: number }).times === 1 ? (r as { stmt: unknown }).stmt : r));
  };
  const stmt = (sql: string, params: unknown[]): Stmt => ({
    sql,
    params,
    bind: (...p) => stmt(sql, p),
    async first() {
      calls.push(['first', enc(this)]);
      if (c.dbThrows) throw new Error('D1_ERROR');
      return c.first ?? null;
    },
  });
  const limiter = (name: 'INGEST_LIMIT' | 'INGEST_IP_LIMIT' | 'ADMIN_LIMIT') => ({
    async limit({ key }: { key: string }) {
      calls.push(['limit', name, key]);
      if (c.limits?.[name] === 'throw') throw new Error('limiter down');
      return { success: c.limits?.[name] !== 'block' };
    },
  });
  const env = {
    DB: {
      prepare: (sql: string) => stmt(sql, []),
      async batch(ss: Stmt[]) {
        calls.push(['batch', runs(ss.map(enc))]);
        if (c.dbThrows) throw new Error('D1_ERROR');
        return ss.map(() => ({ results: results.shift() ?? [] }));
      },
    },
    ASSETS: { fetch: async () => (calls.push(['assets']), new Response('asset')) },
    ADMIN_TOKEN: c.token,
    INGEST_LIMIT: limiter('INGEST_LIMIT'),
    INGEST_IP_LIMIT: limiter('INGEST_IP_LIMIT'),
    ADMIN_LIMIT: limiter('ADMIN_LIMIT'),
  };
  const body = bodyText(c.body);
  if (!body.isWellFormed()) throw new Error(`${c.name}: a request body is always well-formed`);
  const headers = new Headers(c.headers ?? {});
  const req = {
    method: c.method,
    url: 'https://brass.test' + c.pathname,
    headers,
    text: async () => {
      if (c.textThrows) throw new TypeError('body used');
      return body;
    },
  };
  // The clock, for Date.now() and for new Date() alike.
  const { RealDate, error } = { RealDate: Date, error: console.error };
  const clock = c.now ?? 1_800_000_000_000;
  globalThis.Date = class extends RealDate {
    constructor(...args: unknown[]) {
      if (args.length === 0) super(clock);
      else super(...(args as [number]));
    }
    static now() {
      return clock;
    }
  } as DateConstructor;
  console.error = () => calls.push(['logged']);
  try {
    const res: Response = await (worker as unknown as { fetch(r: unknown, e: unknown): Promise<Response> }).fetch(req, env);
    const assets = calls.some((x) => (x as string[])[0] === 'assets');
    if (!assets && (res.headers.get('content-type') !== 'application/json' || res.headers.get('cache-control') !== 'no-store'))
      throw new Error(`${c.name}: unexpected headers`);
    const seen = Object.fromEntries(['content-length', 'cf-connecting-ip', 'authorization'].map((h) => [h, headers.get(h)]).filter(([, v]) => v !== null));
    return { ...c, headers: seen, pathname: new URL(req.url).pathname, status: assets ? 'assets' : res.status, response: await res.text(), calls: calls.filter((x) => (x as string[])[0] !== 'assets') };
  } finally {
    globalThis.Date = RealDate;
    console.error = error;
  }
}

const cases: Case[] = [];
const add = (c: Case) => cases.push(c);
const ok = JSON.stringify({ v: 1, player: 'p-1', session: 's-1', build: 'b', recs: [{ i: 's1.1', k: 'act', at: 1.8e12, gt: 1, d: { c: 'crank' } }] });
const auth = { authorization: 'Bearer secret-token' };

// Routing.
for (const [method, pathname] of [['GET', '/'], ['GET', '/admin/'], ['POST', '/api'], ['POST', '/apix/ingest'], ['GET', '/api/ingest'], ['PUT', '/api/forget'], ['post', '/api/ingest'], ['POST', '/api/'], ['POST', '/api/ingest/'], ['GET', '/api/nope'], ['POST', '/api/admin'], ['GET', '/API/ingest'], ['GET', '/api/admin/%6Fverview'], ['GET', '/api/admin/player/p%2D1']] as const)
  add({ name: `route ${method} ${pathname}`, method, pathname, body: ok, token: 'secret-token', headers: auth });

// Ingest: sizes, limits and failures.
for (const len of ['262144', '262145', ' 0x40001 ', '0x40000', 'lots', '1e6', '', '-1', 'Infinity'])
  add({ name: `content-length ${len}`, method: 'POST', pathname: '/api/ingest', headers: { 'content-length': len }, body: ok });
const room = 262144 - ok.length;
for (const n of [room, room + 1])
  for (const ch of ['x', 'é']) add({ name: `body length ${n} of ${ch}`, method: 'POST', pathname: '/api/ingest', body: { prefix: ok.slice(0, -1) + ',"pad":"', repeat: ch, n: n - 9, suffix: '"}' } });
add({ name: 'body read fails', method: 'POST', pathname: '/api/ingest', textThrows: true });
add({ name: 'ingest rate-limited', method: 'POST', pathname: '/api/ingest', body: ok, limits: { INGEST_LIMIT: 'block' } });
add({ name: 'ingest limiter throws', method: 'POST', pathname: '/api/ingest', body: ok, limits: { INGEST_LIMIT: 'throw' } });
add({ name: 'ingest D1 fails', method: 'POST', pathname: '/api/ingest', body: ok, dbThrows: true });
// Both limiters are asked; either can refuse.
for (const [a, b] of [['block', 'pass'], ['pass', 'block'], ['block', 'block'], ['throw', 'pass'], ['pass', 'throw'], ['throw', 'throw'], ['block', 'throw']] as const)
  add({ name: `ingest limits ${a}/${b}`, method: 'POST', pathname: '/api/ingest', body: ok, headers: { 'cf-connecting-ip': '198.51.100.7' }, limits: { INGEST_LIMIT: a, INGEST_IP_LIMIT: b } });
for (const ip of ['', '2001:db8::1', ' 203.0.113.9 '])
  add({ name: `ingest from ip ${JSON.stringify(ip)}`, method: 'POST', pathname: '/api/ingest', body: ok, headers: { 'cf-connecting-ip': ip } });
// The day comes from the clock; out of range, toISOString throws.
for (const now of [0, 1.5, -1, 951782400000, 8.64e15, -8.64e15, 8.64e15 + 1, 253402300800000, -62198755200000, 1e21])
  add({ name: `ingest at ${now}`, method: 'POST', pathname: '/api/ingest', body: ok, now });
// admit: tombstones, the daily quota and the per-player ceilings, at and past each edge.
const okBytes = ok.length;
const admitCase = (name: string, results: unknown[]) => add({ name: `admit ${name}`, method: 'POST', pathname: '/api/ingest', body: ok, results });
admitCase('tombstone', [[{ 1: 1 }]]);
admitCase('tombstone and quota', [[{ 1: 1 }], [{ recs: 150_000, bytes: 0 }]]);
for (const recs of [149_999, 150_000, '5', '150000', null, true, 1e300, -1e300, 'x'])
  admitCase(`quota recs ${recs}`, [[], [{ recs, bytes: 0 }]]);
for (const bytes of [300 * 1024 * 1024 - okBytes, 300 * 1024 * 1024 - okBytes + 1, String(300 * 1024 * 1024), null])
  admitCase(`quota bytes ${bytes}`, [[], [{ recs: 0, bytes }]]);
admitCase('quota rows beyond the first', [[], [{ recs: 0, bytes: 0 }, { recs: 1e9, bytes: 1e12 }]]);
for (const n of [199_999, 200_000, '200000', '0x30d40', null, 'lots', true, [200_000], 1e300])
  admitCase(`player events ${JSON.stringify(n)}`, [[], [], [{ n }]]);
admitCase('player events, no n', [[], [], [{ m: 1e9 }]]);
for (const n of [40 * 1024 * 1024 - okBytes, 40 * 1024 * 1024 - okBytes + 1, null])
  admitCase(`player snapshot bytes ${n}`, [[], [], [], [{ n }]]);
admitCase('quota before ceilings', [[], [{ recs: 150_000, bytes: 0 }], [{ n: 1e9 }]]);
// 3 + n statements: one batch up to 397 records, then batches of 400; at most 500 records.
for (const n of [1, 396, 397, 398, 499, 500, 501]) {
  const rec = '{"i":"r","k":"ui","at":1,"gt":0.5}';
  add({ name: `${n} records`, method: 'POST', pathname: '/api/ingest', body: { prefix: '{"v":1,"player":"p","session":"s","recs":[', repeat: rec + ',', n: n - 1, suffix: rec + ']}' } });
}
for (const n of [16382, 16383])
  add({ name: `event data ${n + 2}`, method: 'POST', pathname: '/api/ingest', body: JSON.stringify({ v: 1, player: 'p', session: 's', recs: [{ i: 'e', k: 'big', at: 1, gt: 1, d: 'x'.repeat(n) }] }) });
add({ name: 'event data with escapes', method: 'POST', pathname: '/api/ingest', body: JSON.stringify({ v: 1, player: 'p', session: 's', recs: [{ i: 'e', k: 'big', at: 1, gt: 1, d: '\n'.repeat(8192) }] }) });
for (const n of [245760, 245761])
  add({ name: `snapshot save ${n}`, method: 'POST', pathname: '/api/ingest', body: { prefix: '{"v":1,"player":"p","session":"s","recs":[{"i":"n","k":"snap","at":1,"gt":2,"d":{"reason":"auto","save":"', repeat: 'B', n, suffix: '"}}]}' } });

// Forget.
for (const body of ['', '{}', '[]', '"p-1"', '7', 'true', 'null', '{', '{"player":7}', '{"player":"a b"}', '{"player":"p-1"}', '{"player":"p-1","player":"p-2"}', '{"player":["p-1"]}', ' {"player":"p-1"} ', '{"player":"' + 'x'.repeat(64) + '"}', '{"player":"' + 'x'.repeat(65) + '"}', '{"player":"\\u0070"}'])
  add({ name: `forget ${body.slice(0, 30)}`, method: 'POST', pathname: '/api/forget', body });
add({ name: 'forget too large', method: 'POST', pathname: '/api/forget', headers: { 'content-length': '300000' }, body: '{"player":"p-1"}' });
add({ name: 'forget rate-limited', method: 'POST', pathname: '/api/forget', body: '{"player":"p-1"}', limits: { INGEST_LIMIT: 'block' } });
add({ name: 'forget D1 fails', method: 'POST', pathname: '/api/forget', body: '{"player":"p-1"}', dbThrows: true });

// Admin.
const row = () => new Entries(Array.from({ length: int(6) }, () => [pick(['id', 'name', 'at', 'gt', 'data', 'save', 'sessions', '0', '10', 'k']), chance(0.3) ? null : chance(0.5) ? rnum() : rstr(12)]));
const rows = () => Array.from({ length: int(4) }, row);
const plain = (v: unknown): unknown => (v instanceof Entries ? JSON.parse(ser(v)) : Array.isArray(v) ? v.map(plain) : v);
for (const [method, path] of [['GET', 'overview'], ['GET', 'player/p-1'], ['DELETE', 'player/p-1'], ['GET', 'snapshot/n-1'], ['POST', 'overview'], ['HEAD', 'overview'], ['GET', 'overview/'], ['GET', 'player/'], ['PUT', 'player/p-1'], ['DELETE', 'snapshot/n-1'], ['GET', ''], ['GET', 'player/' + 'x'.repeat(65)], ['GET', 'player/p-1/x']] as const)
  add({ name: `admin ${method} ${path}`, method, pathname: `/api/admin/${path}`, token: 'secret-token', headers: auth, results: [[{ id: 'p-1', n: 1 }], [], [{ a: 1.5 }]], first: { id: 'n-1', save: 'BH1:x' } });
for (const [h, token] of [[undefined, 'secret-token'], ['Bearer secret-token', undefined], ['Bearer secret-token', ''], ['Bearer secret-toke', 'secret-token'], ['bearer secret-token', 'secret-token'], ['Bearer  secret-token', 'secret-token'], ['Bearer secret-token ', 'secret-token'], ['Bearer tökén', 'tökén']] as const)
  add({ name: `admin auth ${h} / ${token}`, method: 'GET', pathname: '/api/admin/overview', headers: h === undefined ? {} : { authorization: h }, token });
add({ name: 'admin no such player', method: 'GET', pathname: '/api/admin/player/p-1', token: 'secret-token', headers: auth, results: [[]] });
add({ name: 'admin no such snapshot', method: 'GET', pathname: '/api/admin/snapshot/n-1', token: 'secret-token', headers: auth });
add({ name: 'admin rate-limited', method: 'GET', pathname: '/api/admin/overview', token: 'secret-token', headers: { ...auth, 'cf-connecting-ip': '203.0.113.9' }, limits: { ADMIN_LIMIT: 'block' } });
add({ name: 'admin empty ip', method: 'GET', pathname: '/api/admin/overview', token: 'secret-token', headers: { ...auth, 'cf-connecting-ip': '' } });
add({ name: 'admin D1 fails', method: 'GET', pathname: '/api/admin/overview', token: 'secret-token', headers: auth, dbThrows: true });

// Random requests.
for (let n = 0; n < 500; n++) {
  const body = chance(0.08) ? mutate(rbatch()) : rbatch();
  // `now` travels through JSON, which cannot carry -0.
  const admitRows = () => [chance(0.05) ? [{ 1: 1 }] : [], chance(0.5) ? [] : [{ recs: int(150_010), bytes: chance(0.9) ? int(1e6) : 300 * 1024 * 1024 - int(3000) }], [{ n: chance(0.9) ? int(1000) : 199_990 + int(20) }], chance(0.3) ? [] : [{ n: int(41 * 1024 * 1024) }]];
  if (body.isWellFormed())
    add({
      name: `ingest #${n}`, method: 'POST', pathname: '/api/ingest', body,
      now: chance(0.9) ? 1_800_000_000_000 + n * 86_399_999 : pick([0, 1.5, 1e21]),
      headers: chance(0.3) ? { 'cf-connecting-ip': pick(['203.0.113.9', '2001:db8::1', '']) } : {},
      limits: chance(0.05) ? { INGEST_LIMIT: 'block' } : chance(0.05) ? { INGEST_IP_LIMIT: pick(['block', 'throw'] as const) } : {},
      results: chance(0.5) ? admitRows() : undefined,
    });
}
for (let n = 0; n < 200; n++) {
  const valid = ws() + ser(new Entries([['player', chance(0.7) ? `p-${hex(8)}` : rid()], ...(chance(0.3) ? [[rkey(), rval(1)] as [string, unknown]] : [])])) + ws();
  const body = chance(0.4) ? mutate(valid) : chance(0.2) ? ser(rval(0)) : valid;
  if (body.isWellFormed()) add({ name: `forget #${n}`, method: 'POST', pathname: '/api/forget', body });
}
for (let n = 0; n < 200; n++) {
  const method = pick(['GET', 'GET', 'GET', 'DELETE', 'POST', 'HEAD', 'get']);
  const path = pick(['overview', 'overview', `player/${rid()}`, `player/p-${hex(6)}`, `snapshot/${rid()}`, `snapshot/n-${hex(6)}`, 'x', '']);
  const pathname = new URL(`https://brass.test/api/admin/${path}`).pathname;
  const headers: Record<string, string> = {};
  if (chance(0.85)) headers.authorization = pick(['Bearer secret-token', 'Bearer secret-token', 'Bearer nope', 'secret-token', 'Bearer ']);
  if (chance(0.5)) headers['cf-connecting-ip'] = pick(['203.0.113.9', '2001:db8::1', '']);
  const results = chance(0.2) ? [[]] : Array.from({ length: 5 }, () => plain(rows()));
  add({ name: `admin #${n}`, method, pathname, headers, token: chance(0.9) ? 'secret-token' : undefined, results, first: chance(0.6) ? plain(row()) : null, dbThrows: chance(0.05), limits: chance(0.05) ? { ADMIN_LIMIT: pick(['block', 'throw'] as const) } : {} });
}

// ---- The built-ins on their own.

const bits = (x: number) => {
  const b = new DataView(new ArrayBuffer(8));
  b.setFloat64(0, x);
  return b.getBigUint64(0).toString(16).padStart(16, '0');
};
// Few fractional (or trailing) bits make exact decimal ties between two shortest outputs, which
// ECMAScript breaks towards the even digit: 94253725651651.625 prints as 94253725651651.62.
const mantissa = () => 2 ** 52 + Math.floor(rand() * 2 ** 26) * 2 ** 26 + Math.floor(rand() * 2 ** 26);
const ties = Array.from({ length: 400 }, () => mantissa() * 2 ** (int(21) - 12));
const numbers = [...NUMS, 94253725651651.625, ...Array.from({ length: 300 }, rnum), ...Array.from({ length: 100 }, () => (rand() - 0.5) * 2 ** (int(2098) - 1074)), ...ties].map((x) => [bits(x), String(x)]);
const NUMCHARS = ['0', '1', '5', '9', '.', 'e', 'E', '+', '-', 'x', 'X', 'b', 'B', 'o', 'f', 'a', '_', ' ', '\t', ' ', '﻿', '\u0085', ' ', '　', 'Infinity', 'n', '\ud800'];
const toNumber = [...NUMSTR, ...Array.from({ length: 400 }, () => Array.from({ length: int(8) }, () => pick(NUMCHARS)).join(''))].map((s) => [s, bits(Number(s))]);
const parses: [string, string | null][] = [];
for (let n = 0; n < 600; n++) {
  const valid = ser(rval(0));
  const text = chance(0.5) ? mutate(valid) : valid;
  if (!text.isWellFormed()) continue;
  let out: string | null;
  try {
    out = JSON.stringify(JSON.parse(text));
  } catch {
    out = null;
  }
  parses.push([text, out]);
}
const conversions = Array.from({ length: 400 }, () => {
  const text = ser(rval(0));
  const v = JSON.parse(text);
  const attempt = (f: () => unknown) => {
    try {
      const r = f();
      return typeof r === 'number' ? bits(r) : r;
    } catch (e) {
      return { throws: (e as Error).name };
    }
  };
  return [text, attempt(() => String(v)), attempt(() => Number(v))];
});
// Which values V8's JSON.stringify serializes on its recursive path rather than its iterative fast
// path: wrapped in 30000 arrays, only the recursive path runs out of stack.
const SHAPE_KEYS = ['a', 'k', 'toJSON', 'tojson', '__proto__', '0', '7', '01', '-1', '1e3', '4294967294', '4294967295', ' 1', 'length'];
const shape = (depth: number): string => {
  if (depth > 3 || chance(0.3)) return pick(['1', '"s"', 'null', '[]', '{}', '1.5']);
  if (chance(0.4)) return '[' + Array.from({ length: int(4) }, () => shape(depth + 1)).join(',') + ']';
  if (chance(0.2)) {
    const n = 118 + int(16);
    const keys = Array.from({ length: n }, () => `m${int(chance(0.5) ? n : 400)}`);
    if (chance(0.3)) keys[int(n)] = pick(SHAPE_KEYS);
    return '{' + keys.map((k) => `${JSON.stringify(k)}:${shape(4)}`).join(',') + '}';
  }
  return '{' + Array.from({ length: int(5) }, () => `${JSON.stringify(pick(SHAPE_KEYS))}:${shape(depth + 1)}`).join(',') + '}';
};
const recursive = (text: string) => {
  try {
    JSON.stringify(JSON.parse('['.repeat(30000) + text + ']'.repeat(30000)));
    return false;
  } catch {
    return true;
  }
};
const stringifyPaths = Array.from({ length: 500 }, () => shape(0)).map((text) => [text, recursive(text)]);

const out = [];
for (const c of cases) out.push(await run(c));
mkdirSync('crates/worker/tests/fixtures', { recursive: true });
writeFileSync('crates/worker/tests/fixtures/worker.json', JSON.stringify({ sql: sqls, cases: out, numbers, toNumber, parses, conversions, stringifyPaths }) + '\n');
console.log(`${out.length} requests, ${sqls.length} statements, ${numbers.length} numbers, ${toNumber.length} strings, ${parses.length} parses, ${conversions.length} conversions, ${stringifyPaths.length} stringify paths (${stringifyPaths.filter(([, r]) => r).length} recursive)`);
