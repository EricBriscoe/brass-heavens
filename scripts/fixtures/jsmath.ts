// Generates crates/engine/tests/fixtures/jsmath.json: V8's Math.log, Math.log10 and Math.pow on the
// arguments the engine feeds them, as exact bit patterns. Run: npx vite-node scripts/fixtures/jsmath.ts
import { writeFileSync, mkdirSync } from 'node:fs';

let seed = 0x6a73;
function rand(): number {
  seed = (seed + 0x6d2b79f5) >>> 0;
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
}
const view = new DataView(new ArrayBuffer(8));
const hex = (x: number) => { view.setFloat64(0, x); return view.getBigUint64(0).toString(16).padStart(16, '0'); };

/** Arguments shaped like the engine's: masses, periods, insight, log-space differences. */
function arg(): number {
  const k = rand();
  if (k < 0.3) return 1 + rand() * 9;
  if (k < 0.5) return Math.floor(rand() * 2000) + 1;
  if (k < 0.7) return 10 ** ((rand() - 0.5) * 80);
  if (k < 0.8) return 1 + rand() * 1e-6;
  if (k < 0.9) return rand();
  return Math.exp((rand() - 0.5) * 1400);
}

const cases: string[][] = [];
const special = [0, -0, 1, -1, 2, 4, 10, 16, 0.5, 1e-310, 5e-324, 1.7976931348623157e308, Infinity, -Infinity, NaN, -3];
for (const x of special) {
  cases.push(['log', hex(x), hex(Math.log(x))]);
  cases.push(['log10', hex(x), hex(Math.log10(x))]);
}
for (let i = 0; i < 2500; i++) {
  const x = arg();
  cases.push(['log', hex(x), hex(Math.log(x))]);
  cases.push(['log10', hex(x), hex(Math.log10(x))]);
}
const powSpecial: [number, number][] = [
  [10, 0], [10, 1], [10, -1], [10, 0.5], [1, Infinity], [-1, Infinity], [1, NaN], [NaN, 0], [0, -1], [-0, -1], [-0, 0.5], [-8, 1 / 3], [-2, 3], [-2, 0.5],
  [2, 1024], [2, -1075], [1.2, 24], [4, 2.5], [10, 308.25], [10, -323.5], [Infinity, -2], [-Infinity, 3], [0.5, Infinity],
];
for (const [x, y] of powSpecial) cases.push(['pow', hex(x), hex(y), hex(Math.pow(x, y))]);
for (let i = 0; i < 4000; i++) {
  const k = rand();
  let x: number, y: number;
  if (k < 0.5) { x = 10; y = (rand() - 0.5) * (rand() < 0.5 ? 2 : 60); }
  else if (k < 0.6) { x = 1.2; y = Math.floor(rand() * 25); }
  else if (k < 0.7) { x = 4; y = Math.floor(rand() * 12); }
  else if (k < 0.8) { x = rand(); y = 1.3; }
  else if (k < 0.9) { x = rand() * 60; y = 1.5; }
  else { x = arg(); y = (rand() - 0.5) * 8; }
  cases.push(['pow', hex(x), hex(y), hex(x ** y)]);
}
mkdirSync('crates/engine/tests/fixtures', { recursive: true });
writeFileSync('crates/engine/tests/fixtures/jsmath.json', JSON.stringify({ node: process.version, platform: `${process.platform}-${process.arch}`, cases }));
console.log(`${cases.length} cases`);
