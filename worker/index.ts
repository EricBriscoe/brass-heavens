/**
 * Brass Heavens playtest API. Static files are served by Workers Static Assets; only /api/* reaches
 * this script. Friends' games POST batched records to /api/ingest; the owner reads them through
 * /api/admin/* with a bearer token.
 */
import { checkAdmin, parseBatch, MAX_BODY, type Batch } from './schema';

interface Env {
  DB: D1Database;
  ASSETS: Fetcher;
  ADMIN_TOKEN?: string;
  INGEST_LIMIT: RateLimit;
  INGEST_IP_LIMIT: RateLimit;
  ADMIN_LIMIT: RateLimit;
}

const json = (body: unknown, status = 200) =>
  new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json', 'cache-control': 'no-store' } });
const MAX_DATA = 16 * 1024;
const MAX_SNAP = 240 * 1024;
/** Ceilings that keep anyone holding the URL from filling the database or the bill. */
export const LIMITS = { dayRecs: 150_000, dayBytes: 300 * 1024 * 1024, playerEvents: 200_000, playerSnapBytes: 40 * 1024 * 1024, overviewPlayers: 500 };

async function readBody(req: Request): Promise<string | null> {
  const len = Number(req.headers.get('content-length') ?? '0');
  if (len > MAX_BODY) return null;
  const text = await req.text();
  return text.length > MAX_BODY ? null : text;
}

type Refusal = { status: number; error: string };

/** Deleted players stay deleted; daily and per-player ceilings hold. */
async function admit(b: Batch, bytes: number, env: Env, day: string): Promise<Refusal | null> {
  const [gone, quota, events, snaps] = await env.DB.batch([
    env.DB.prepare('SELECT 1 FROM forgotten WHERE player_id = ?1').bind(b.player),
    env.DB.prepare('SELECT recs, bytes FROM quota WHERE day = ?1').bind(day),
    env.DB.prepare('SELECT COUNT(*) AS n FROM events WHERE player_id = ?1').bind(b.player),
    env.DB.prepare('SELECT COALESCE(SUM(size), 0) AS n FROM snapshots WHERE player_id = ?1').bind(b.player),
  ]);
  if (gone.results.length) return { status: 410, error: 'deleted' };
  const q = (quota.results[0] ?? { recs: 0, bytes: 0 }) as { recs: number; bytes: number };
  if (q.recs + b.recs.length > LIMITS.dayRecs || q.bytes + bytes > LIMITS.dayBytes) return { status: 503, error: 'daily quota' };
  const n = (r: D1Result) => Number((r.results[0] as { n?: number } | undefined)?.n ?? 0);
  if (n(events) + b.recs.length > LIMITS.playerEvents || n(snaps) + bytes > LIMITS.playerSnapBytes) return { status: 413, error: 'player full' };
  return null;
}

async function ingest(b: Batch, bytes: number, env: Env, day: string): Promise<number> {
  const now = Date.now();
  const device = b.device ? JSON.stringify(b.device) : null;
  const stmts: D1PreparedStatement[] = [
    env.DB.prepare(
      `INSERT INTO players (id, name, first_seen, last_seen, build, device) VALUES (?1, ?2, ?3, ?3, ?4, ?5)
       ON CONFLICT(id) DO UPDATE SET last_seen = ?3, build = ?4, device = COALESCE(?5, device), name = COALESCE(?2, name)`,
    ).bind(b.player, b.name ?? null, now, b.build, device),
    env.DB.prepare(
      `INSERT INTO sessions (id, player_id, started_at, last_at, build, device) VALUES (?1, ?2, ?3, ?3, ?4, ?5)
       ON CONFLICT(id) DO UPDATE SET last_at = ?3`,
    ).bind(b.session, b.player, now, b.build, device),
    env.DB.prepare(
      `INSERT INTO quota (day, recs, bytes) VALUES (?1, ?2, ?3) ON CONFLICT(day) DO UPDATE SET recs = recs + ?2, bytes = bytes + ?3`,
    ).bind(day, b.recs.length, bytes),
  ];
  let stored = 0;
  for (const r of b.recs) {
    if (r.k === 'snap') {
      const d = r.d as { save?: unknown; reason?: unknown; night?: unknown; age?: unknown; play?: unknown } | undefined;
      if (!d || typeof d.save !== 'string' || d.save.length > MAX_SNAP) continue;
      stmts.push(
        env.DB.prepare(
          `INSERT OR IGNORE INTO snapshots (id, player_id, session_id, at, gt, reason, night, age, play, size, save) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)`,
        ).bind(r.i, b.player, b.session, r.at, r.gt, String(d.reason ?? '').slice(0, 24), Number(d.night) || 0, Number(d.age) || 0, Number(d.play) || 0, d.save.length, d.save),
      );
    } else {
      const data = r.d === undefined ? null : JSON.stringify(r.d);
      if (data && data.length > MAX_DATA) continue;
      stmts.push(
        env.DB.prepare(`INSERT OR IGNORE INTO events (id, player_id, session_id, kind, at, gt, data) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)`).bind(
          r.i, b.player, b.session, r.k, r.at, r.gt, data,
        ),
      );
    }
    stored++;
  }
  for (let i = 0; i < stmts.length; i += 400) await env.DB.batch(stmts.slice(i, i + 400));
  return stored;
}

async function forget(player: string, env: Env): Promise<void> {
  await env.DB.batch(
    ['events', 'snapshots', 'sessions'].map((t) => env.DB.prepare(`DELETE FROM ${t} WHERE player_id = ?1`).bind(player)).concat(
      env.DB.prepare('DELETE FROM players WHERE id = ?1').bind(player),
      env.DB.prepare('INSERT OR REPLACE INTO forgotten (player_id, at) VALUES (?1, ?2)').bind(player, Date.now()),
    ),
  );
}

async function admin(url: URL, req: Request, env: Env): Promise<Response> {
  const path = url.pathname.replace(/^\/api\/admin\/?/, '');
  if (req.method === 'GET' && path === 'overview') {
    const [players, milestones, errors] = await env.DB.batch([
      env.DB.prepare(
        `SELECT p.id, p.name, p.first_seen, p.last_seen, p.build, p.device,
          (SELECT COUNT(*) FROM sessions s WHERE s.player_id = p.id) AS sessions,
          (SELECT json_object('play', json_extract(data, '$.play'), 'night', json_extract(data, '$.night'), 'age', json_extract(data, '$.age'), 'codex', json_extract(data, '$.codex'))
             FROM events e WHERE e.player_id = p.id AND e.kind = 'metric' ORDER BY e.at DESC LIMIT 1) AS last_metric,
          (SELECT COUNT(*) FROM events e WHERE e.player_id = p.id AND e.kind = 'err') AS errors,
          (SELECT COUNT(*) FROM events e WHERE e.player_id = p.id AND e.kind = 'flag') AS flags,
          (SELECT COUNT(*) FROM snapshots n WHERE n.player_id = p.id) AS snapshots
         FROM players p ORDER BY p.last_seen DESC LIMIT ?1`,
      ).bind(LIMITS.overviewPlayers),
      env.DB.prepare(
        `SELECT player_id, json_object('id', json_extract(data, '$.id'), 'play', json_extract(data, '$.play'), 'late', json_extract(data, '$.late')) AS data, gt, at
         FROM events WHERE kind = 'milestone' ORDER BY at LIMIT 20000`,
      ),
      env.DB.prepare(`SELECT e.player_id, p.name, e.data, e.at FROM events e LEFT JOIN players p ON p.id = e.player_id WHERE e.kind = 'err' ORDER BY e.at DESC LIMIT 50`),
    ]);
    return json({ players: players.results, milestones: milestones.results, errors: errors.results });
  }
  let m = path.match(/^player\/([\w.:-]{1,64})$/);
  if (m && req.method === 'GET') {
    const id = m[1];
    const [player, sessions, snapshots, events, metrics] = await env.DB.batch([
      env.DB.prepare('SELECT * FROM players WHERE id = ?1').bind(id),
      env.DB.prepare('SELECT * FROM sessions WHERE player_id = ?1 ORDER BY started_at').bind(id),
      env.DB.prepare('SELECT id, session_id, at, gt, reason, night, age, play, size FROM snapshots WHERE player_id = ?1 ORDER BY at').bind(id),
      env.DB.prepare(`SELECT id, session_id, kind, at, gt, data FROM events WHERE player_id = ?1 AND kind != 'metric' ORDER BY at, id LIMIT 30000`).bind(id),
      env.DB.prepare(`SELECT at, gt, data FROM events WHERE player_id = ?1 AND kind = 'metric' ORDER BY at LIMIT 20000`).bind(id),
    ]);
    if (!player.results.length) return json({ error: 'no such player' }, 404);
    return json({ player: player.results[0], sessions: sessions.results, snapshots: snapshots.results, events: events.results, metrics: metrics.results });
  }
  if (m && req.method === 'DELETE') {
    await forget(m[1], env);
    return json({ ok: true });
  }
  m = path.match(/^snapshot\/([\w.:-]{1,64})$/);
  if (m && req.method === 'GET') {
    const row = await env.DB.prepare('SELECT * FROM snapshots WHERE id = ?1').bind(m[1]).first();
    return row ? json(row) : json({ error: 'no such snapshot' }, 404);
  }
  return json({ error: 'not found' }, 404);
}

export default {
  async fetch(req, env): Promise<Response> {
    const url = new URL(req.url);
    if (!url.pathname.startsWith('/api/')) return env.ASSETS.fetch(req);
    try {
      if (url.pathname === '/api/ingest' && req.method === 'POST') {
        const body = await readBody(req);
        if (body === null) return json({ error: 'too large' }, 413);
        const parsed = parseBatch(body);
        if (!parsed.ok) return json({ error: parsed.error }, 400);
        const ip = req.headers.get('cf-connecting-ip') ?? 'local';
        const [byPlayer, byIp] = await Promise.all([env.INGEST_LIMIT.limit({ key: parsed.batch.player }), env.INGEST_IP_LIMIT.limit({ key: ip })]);
        if (!byPlayer.success || !byIp.success) return json({ error: 'slow down' }, 429);
        const day = new Date().toISOString().slice(0, 10);
        const refusal = await admit(parsed.batch, body.length, env, day);
        if (refusal) return json({ error: refusal.error }, refusal.status);
        const stored = await ingest(parsed.batch, body.length, env, day);
        return json({ ok: true, stored });
      }
      if (url.pathname === '/api/forget' && req.method === 'POST') {
        const body = await readBody(req);
        const player = body ? (JSON.parse(body) as { player?: unknown }).player : null;
        if (typeof player !== 'string' || !/^[\w.:-]{1,64}$/.test(player)) return json({ error: 'bad player' }, 400);
        const { success } = await env.INGEST_LIMIT.limit({ key: player });
        if (!success) return json({ error: 'slow down' }, 429);
        await forget(player, env);
        return json({ ok: true });
      }
      if (url.pathname.startsWith('/api/admin/')) {
        const ip = req.headers.get('cf-connecting-ip') ?? 'local';
        const { success } = await env.ADMIN_LIMIT.limit({ key: ip });
        if (!success) return json({ error: 'slow down' }, 429);
        if (!checkAdmin(req, env.ADMIN_TOKEN)) return json({ error: 'unauthorized' }, 401);
        return await admin(url, req, env);
      }
      return json({ error: 'not found' }, 404);
    } catch (e) {
      console.error('api error', url.pathname, e);
      return json({ error: 'server error' }, 500);
    }
  },
} satisfies ExportedHandler<Env>;
