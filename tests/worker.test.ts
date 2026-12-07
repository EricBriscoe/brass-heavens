import { describe, it, expect } from 'vitest';
import { parseBatch, MAX_BODY } from '../worker/schema';

const rec = (over: Record<string, unknown> = {}) => ({ i: 's1.1', k: 'act', at: 1_800_000_000_000, gt: 12.5, d: { c: 'crank' }, ...over });
const batch = (over: Record<string, unknown> = {}) => ({ v: 1, player: 'p-0123456789abcdef', session: 's-0123456789abcdef', build: 'abc', recs: [rec()], ...over });

describe('ingest validation', () => {
  it('accepts a well-formed batch', () => {
    const r = parseBatch(JSON.stringify(batch({ name: 'Sam', device: { mobile: true, w: 390, h: 844, browser: 'Chrome' } })));
    expect(r.ok).toBe(true);
    if (r.ok) {
      expect(r.batch.recs).toHaveLength(1);
      expect(r.batch.name).toBe('Sam');
    }
  });
  it('rejects bodies over the size cap', () => {
    expect(parseBatch('x'.repeat(MAX_BODY + 1)).ok).toBe(false);
  });
  it('rejects malformed JSON, wrong versions and bad ids', () => {
    for (const body of ['{', '[]', JSON.stringify(batch({ v: 2 })), JSON.stringify(batch({ player: '' })), JSON.stringify(batch({ player: 'x'.repeat(100) })), JSON.stringify(batch({ session: 7 }))])
      expect(parseBatch(body).ok).toBe(false);
  });
  it('drops wrong-type records but keeps the good ones', () => {
    const r = parseBatch(JSON.stringify(batch({ recs: [rec(), rec({ k: 7 }), rec({ at: 'now' }), rec({ i: '' }), rec({ k: 'x'.repeat(40) }), rec({ i: 's1.2' })] })));
    expect(r.ok).toBe(true);
    if (r.ok) expect(r.batch.recs.map((x) => x.i)).toEqual(['s1.1', 's1.2']);
  });
  it('rejects too many records and trims long names', () => {
    expect(parseBatch(JSON.stringify(batch({ recs: Array.from({ length: 2001 }, (_, n) => rec({ i: `s.${n}` })) }))).ok).toBe(false);
    const r = parseBatch(JSON.stringify(batch({ name: '  ' + 'n'.repeat(80) + '  ' })));
    expect(r.ok && r.batch.name!.length).toBe(40);
  });
});

describe('admin auth', () => {
  it('accepts only the exact bearer token', async () => {
    const { checkAdmin } = await import('../worker/schema');
    const req = (h?: string) => new Request('https://x/api/admin/players', { headers: h ? { authorization: h } : {} });
    expect(checkAdmin(req(), 'secret-token-123')).toBe(false);
    expect(checkAdmin(req('Bearer wrong'), 'secret-token-123')).toBe(false);
    expect(checkAdmin(req('Bearer secret-token-12'), 'secret-token-123')).toBe(false);
    expect(checkAdmin(req('Bearer secret-token-123'), 'secret-token-123')).toBe(true);
    expect(checkAdmin(req('Bearer secret-token-123'), undefined)).toBe(false);
    expect(checkAdmin(req('Bearer '), '')).toBe(false);
  });
});

describe('ingest limits (security review)', () => {
  it('rejects batches over 500 records', () => {
    const recs = Array.from({ length: 501 }, (_, n) => ({ i: `s.${n}`, k: 'act', at: 1, gt: 0, d: {} }));
    expect(parseBatch(JSON.stringify({ v: 1, player: 'player-1', session: 's', build: 'b', recs })).ok).toBe(false);
  });
});
