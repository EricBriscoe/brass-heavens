// Generates crates/game/tests/fixtures/format.json: the TS formatter's output the Rust one must match.
// Run: npx vite-node scripts/fixtures/format.ts
import Decimal from 'break_infinity.js';
import { writeFileSync, mkdirSync } from 'node:fs';
import { fmt, fmtLog, fmtTime } from '../../src/app/format';

let seed = 7;
const rand = () => ((seed = (seed * 1103515245 + 12345) % 2 ** 31) / 2 ** 31);
const notations = ['scientific', 'engineering', 'named'] as const;
const num = (x: number) => (Number.isFinite(x) ? x : String(x));
const cases: Record<string, unknown>[] = [];
const nums = [0, -0, 0.125, 0.135, 1.005, 2.5, 9.995, 10.05, 99.95, 100.5, 999.5, 1000, 1234.5, -1234.5, 999999.5, 1e6, 9.995e6, 9.9995e8, 999.5e6, 1e21, 1e33, 1e36, 123456789, NaN, Infinity, -Infinity, -7.25, 0.001, 0.005];
for (let i = 0; i < 300; i++) nums.push((rand() < 0.2 ? -1 : 1) * (1 + rand() * 9) * 10 ** Math.floor(rand() * 40 - 4));
for (let i = 0; i < 60; i++) nums.push(Math.round(rand() * 2000) / 2 / 10 ** Math.floor(rand() * 3));
for (const x of nums) for (const n of notations) cases.push({ op: 'num', x: num(x), n, s: fmt(x, n) });
const decs = ['1e400', '2e400', '9.995e400', '-3.5e1000', '5e6', '9.9999e5', '0', '1.2345e9000000000000000'];
for (let i = 0; i < 120; i++) decs.push(Decimal.fromMantissaExponent(1 + rand() * 9, Math.floor(rand() * 1e5)).toString());
for (const d of decs) for (const n of notations) cases.push({ op: 'dec', a: d, n, s: fmt(new Decimal(d), n) });
const logs = [-Infinity, NaN, 0, 2.5, 5.999, 6, 9.5, 12.0004, 302.9999999, 1e5 + 0.3];
for (let i = 0; i < 80; i++) logs.push(rand() * 200 - 2);
for (const l of logs) for (const n of notations) cases.push({ op: 'log', x: num(l), n, s: fmtLog(l, n) });
for (const t of [0, 0.2, 5, 59.5, 60, 3599.1, 3600, 3725, 86399, 86400, 90061, 365 * 86400, 365 * 86400 + 1, Infinity, NaN, -5]) cases.push({ op: 'time', x: num(t), s: fmtTime(t) });
mkdirSync('crates/game/tests/fixtures', { recursive: true });
writeFileSync('crates/game/tests/fixtures/format.json', JSON.stringify(cases).replace(/},{/g, '},\n{') + '\n');
console.log(`${cases.length} format cases`);
