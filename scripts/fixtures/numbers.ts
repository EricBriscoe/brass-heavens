// Generates crates/engine/tests/fixtures/format.json: V8's String(x), x.toFixed(f), x.toExponential(f)
// and break_infinity's Decimal#toExponential, for crates/engine/tests/format.rs. Numbers are exact bit
// patterns. The String(x) cases include a sweep of exact decimal ties (k/2^n whose exact value is
// one digit longer than its shortest form and ends in 5), where V8 picks the even neighbour.
// Run: npx vite-node scripts/fixtures/numbers.ts
import { writeFileSync } from 'node:fs';
import Decimal from 'break_infinity.js';

let seed = 0x6e756d;
function rand(): number {
  seed = (seed + 0x6d2b79f5) >>> 0;
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
}
const view = new DataView(new ArrayBuffer(8));
const hex = (x: number) => { view.setFloat64(0, x); return view.getBigUint64(0).toString(16).padStart(16, '0'); };
const fromBits = (b: bigint) => { view.setBigUint64(0, b); return view.getFloat64(0); };

/** Exact decimal significand of a finite positive double whose value is k / 2^n (k, n integers). */
function exactDigits(x: number): string {
  let n = 0n;
  let k = x;
  while (!Number.isInteger(k)) { k *= 2; n++; }
  const v = BigInt(k) * 5n ** n;
  return v.toString().replace(/0+$/, '');
}
/** The shortest significand String(x) printed. */
const shortDigits = (s: string) => s.replace(/^-/, '').replace(/e.*$/, '').replace('.', '').replace(/^0+/, '').replace(/0+$/, '');
const isTie = (x: number) => {
  const e = exactDigits(Math.abs(x));
  return e.length === shortDigits(String(x)).length + 1 && e.endsWith('5');
};

// --- String(x)
const strings: string[][] = [];
const add = (x: number) => strings.push([hex(x), String(x)]);
for (const x of [0, -0, NaN, Infinity, -Infinity, 1, -1, 0.1, 0.2 + 0.1, 1 / 3, 123456789, 1e21, 999999999999999900000, 1e-6, 1e-7, 1.5e-7,
  5e-324, 2.2250738585072014e-308, 1.7976931348623157e308, 2 ** 53, 2 ** 53 + 2, 9007199254740993, 0.000001234, 123e-20, 1e300, -2.5e-8])
  add(x);
// The two ties the worker port found.
add(754029805213213 / 8);
add(64354490594277 / 32);
// Exact ties: k/2^n for odd k of every size; keep every tie and a sample of the rest.
let ties = 0;
let others = 0;
for (let n = 1; n <= 12; n++)
  for (let bits = 20; bits <= 53; bits++)
    for (let i = 0; i < 400; i++) {
      const k0 = Math.floor((1 + rand()) * 2 ** (bits - 1));
      const x = (k0 % 2 === 0 ? k0 + 1 : k0) / 2 ** n;
      if (!Number.isFinite(x) || x >= 2 ** 53) continue;
      for (const y of [x, x * 10 ** -Math.floor(rand() * 8), x * 10 ** Math.floor(rand() * 8)]) {
        if (Number.isInteger(y * 2 ** 40) && isTie(y)) { if (rand() < 0.25) { add(y); ties++; } }
        else if (rand() < 0.01) { add(y); others++; }
      }
    }
// Random doubles of every magnitude, and short decimals.
for (let i = 0; i < 3000; i++) {
  const b = (BigInt(Math.floor(rand() * 2 ** 32)) << 32n) | BigInt(Math.floor(rand() * 2 ** 32));
  const x = fromBits(b);
  if (Number.isFinite(x)) add(x);
}
for (let i = 0; i < 1000; i++) add(Number((rand() * 10 ** Math.floor(rand() * 30 - 10)).toPrecision(1 + Math.floor(rand() * 17))));

// --- toFixed / toExponential / Decimal#toExponential
const fixed: (string | number)[][] = [];
for (const x of [0, -0, 0.5, 1.5, 2.5, -2.5, 0.05, 1.45, 1.005, 123.456, -0.0001, 954.4999999, 99.95, 1e20, 1.5e21, -Infinity, NaN, 6.191736422399997, 0.125, 1e-7, 12345678.9, 954.5, 15.45, 1e65])
  for (const f of [0, 1, 2, 3]) fixed.push([hex(x), f, x.toFixed(f)]);
const exp: (string | number)[][] = [];
for (const x of [0, 1, -1, 0.5, 123456, 9.995, 9.994999, 1.5e300, 2.5e-300, 5e-324, 1e21, -7.125e10, 86514.200911138, 6.06e8, 1.169e17, 8.0745e45])
  for (const f of [0, 2, 5]) exp.push([hex(x), f, x.toExponential(f)]);
const dec: (string | number)[][] = [];
for (const s of ['0', '86514.200911138', '1.5e420', '2.5e300', '-3.25e1000', '9.996e5000', '1e-500', '123', '3.81e66', '1.69e71'])
  for (const f of [0, 2, 4]) dec.push([s, f, new Decimal(s).toExponential(f)]);

writeFileSync('crates/engine/tests/fixtures/format.json', JSON.stringify({ strings, fixed, exp, dec }));
console.log(`String(x): ${strings.length} cases (${ties} exact ties, ${others} sampled non-ties in the sweep); toFixed ${fixed.length}, toExponential ${exp.length}, Decimal ${dec.length}`);
