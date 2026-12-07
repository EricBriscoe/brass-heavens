// Generates crates/engine/tests/fixtures/lz.json: what lz-string's decompressFromBase64 makes of real
// export bodies, truncated and corrupted ones, and garbage, for the engine's own decompressor
// (crates/engine/src/lz.rs). Outputs are given as their length and FNV-1a hash, or null.
// Run: npx vite-node scripts/fixtures/lz.ts
import { writeFileSync } from 'node:fs';
import LZString from 'lz-string';

let seed = 0x6c7a;
function rand(): number {
  seed = (seed + 0x6d2b79f5) >>> 0;
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
}
const pick = <T>(xs: readonly T[]) => xs[Math.floor(rand() * xs.length)];
/** Length and 64-bit FNV-1a hash of the UTF-16 code units (low byte, then high byte), as "len:hash". */
function digest(s: string): string {
  let h = 0xcbf29ce484222325n;
  for (let i = 0; i < s.length; i++) {
    const u = s.charCodeAt(i);
    for (const b of [u & 0xff, u >> 8]) h = ((h ^ BigInt(b)) * 0x100000001b3n) & 0xffffffffffffffffn;
  }
  return `${s.length}:${h.toString(16).padStart(16, '0')}`;
}
const B64 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/=';

function text(): string {
  const kind = rand();
  const n = Math.floor(rand() * 400);
  if (kind < 0.3) return Array.from({ length: n }, () => pick(['{"lumen":"1e5",', '"x":0.25,', '[1,2,3]', 'gears', 'aaaa', '\n'])).join('');
  if (kind < 0.6) return Array.from({ length: n }, () => String.fromCharCode(32 + Math.floor(rand() * 95))).join('');
  if (kind < 0.8) return Array.from({ length: n }, () => pick(['é', '★', '✦', '𝄞', 'a', '\u0000', '￿'])).join('');
  return 'a'.repeat(n * 50);
}

// Each case: [input, output] with output "length:hash", null, or {throws: message} (lz-string
// 1.5.0 reads `w.charAt` of an undefined w on some corrupt bodies).
const cases: [string, string | null | { throws: string }][] = [];
const add = (input: string) => {
  let out: string | null;
  try {
    out = LZString.decompressFromBase64(input);
  } catch (e) {
    cases.push([input, { throws: (e as Error).message }]);
    return;
  }
  if (out !== null && out.length > 50_000) return;
  cases.push([input, out === null ? null : digest(out)]);
};
for (const s of ['', 'a', '\u0000', '𝄞', ' '.repeat(5)]) add(LZString.compressToBase64(s));
for (let i = 0; i < 300; i++) {
  const c = LZString.compressToBase64(text());
  add(c);
  add(c.slice(0, Math.floor(rand() * c.length)));
  const k = Math.floor(rand() * c.length);
  add(c.slice(0, k) + pick([...B64, '!', ' ', 'é', '𝄞']) + c.slice(k + 1));
  add(c.replace(/=+$/, ''));
}
for (let i = 0; i < 600; i++) add(Array.from({ length: Math.floor(rand() * 60) }, () => pick([...B64, '-', '_', '.', ' ', 'é'])).join(''));

writeFileSync('crates/engine/tests/fixtures/lz.json', JSON.stringify({ version: '1.5.0', cases }));
const throws = cases.filter((c) => c[1] !== null && typeof c[1] === 'object').length;
console.log(`${cases.length} cases (${cases.filter((c) => c[1] === null).length} null, ${throws} throw)`);
