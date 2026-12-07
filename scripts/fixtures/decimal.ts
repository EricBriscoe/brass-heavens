// Generates crates/engine/tests/fixtures/decimal.json: break_infinity.js results the Rust Decimal must match.
// Run: npx vite-node scripts/fixtures/decimal.ts
import Decimal from 'break_infinity.js';
import { writeFileSync, mkdirSync } from 'node:fs';

let seed = 0x5eed;
function rand(): number {
  seed |= 0;
  seed = (seed + 0x6d2b79f5) | 0;
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
}
const pick = <T>(xs: T[]): T => xs[Math.floor(rand() * xs.length)];

/** JSON cannot carry NaN or ±Infinity, so those travel as strings. */
const num = (x: number) => (Number.isFinite(x) ? x : String(x));
const out = (d: Decimal) => ({ m: num(d.m), e: num(d.e), s: d.toString() });

function randNumber(): number {
  const kind = rand();
  if (kind < 0.15) return Math.floor(rand() * 1000);
  if (kind < 0.25) return pick([0, 1, 2, 10, 116, 299, 1e21, 1e-7, 0.1, 0.3, 5e-324, 1.7976931348623157e308, 9007199254740993, 123456789.123]);
  const sign = rand() < 0.15 ? -1 : 1;
  return sign * (1 + rand() * 9) * 10 ** Math.floor(rand() * 60 - 20);
}
function randDecimal(): Decimal {
  const kind = rand();
  if (kind < 0.3) return new Decimal(randNumber());
  if (kind < 0.35) return new Decimal(0);
  const sign = rand() < 0.1 ? -1 : 1;
  const e = pick([Math.floor(rand() * 40 - 10), Math.floor(rand() * 700 - 350), Math.floor(rand() * 2e6)]);
  return Decimal.fromMantissaExponent(sign * (1 + rand() * 9), e);
}

const cases: Record<string, unknown>[] = [];
// JS Number formatting (Rust must print numbers the way JS does).
for (const x of [0, -0, 1, -1, 0.1, 1e21, 1e20, 123e20, 1e-6, 1e-7, 1.5e-7, 5e-324, 1.7976931348623157e308, 116, 115.99999999999999, 1 / 3, 2 / 3, 1234.5678, 9007199254740993, 1e300, -2.5e-10])
  cases.push({ op: 'numstr', x: num(x), s: String(x) });
for (let i = 0; i < 80; i++) { const x = randNumber(); cases.push({ op: 'numstr', x, s: String(x) }); }

// Parsing what toString wrote, plus hand-written strings.
const strs = ['0', '1', '1e+30', '1.5e+30', '2.5e-12', '123456', '1e5', '9.99e+9000000000000000', 'Infinity', '-Infinity', '0.000001', '1e-7', '  42', '12.5abc', '1e+21', '-3.25e+400'];
for (let i = 0; i < 120; i++) strs.push(randDecimal().toString());
for (const a of strs) cases.push({ op: 'parse', a, ...out(new Decimal(a)) });

for (let i = 0; i < 80; i++) { const x = randNumber(); cases.push({ op: 'num', x: num(x), ...out(new Decimal(x)) }); }
for (let i = 0; i < 40; i++) {
  const m = (rand() < 0.5 ? 1 : 10 ** Math.floor(rand() * 6 - 3)) * (1 + rand() * 99);
  const e = Math.floor(rand() * 600 - 300);
  cases.push({ op: 'me', x: m, y: e, ...out(Decimal.fromMantissaExponent(m, e)) });
}

for (let i = 0; i < 400; i++) {
  // Operands travel as strings (as in saves), so compute from what the strings parse back to.
  const as = randDecimal().toString(), bs = randDecimal().toString(), x = randNumber();
  const a = new Decimal(as), b = new Decimal(bs);
  const op = pick(['add', 'sub', 'mul', 'div', 'addn', 'subn', 'muln', 'divn', 'cmp', 'maxn', 'log10', 'tonum']);
  switch (op) {
    case 'add': cases.push({ op, a: as, b: bs, ...out(a.add(b)) }); break;
    case 'sub': cases.push({ op, a: as, b: bs, ...out(a.sub(b)) }); break;
    case 'mul': cases.push({ op, a: as, b: bs, ...out(a.mul(b)) }); break;
    case 'div': if (b.m !== 0) cases.push({ op, a: as, b: bs, ...out(a.div(b)) }); break;
    case 'addn': cases.push({ op, a: as, x, ...out(a.add(x)) }); break;
    case 'subn': cases.push({ op, a: as, x, ...out(a.sub(x)) }); break;
    case 'muln': cases.push({ op, a: as, x, ...out(a.mul(x)) }); break;
    case 'divn': if (x !== 0) cases.push({ op, a: as, x, ...out(a.div(x)) }); break;
    case 'cmp': cases.push({ op, a: as, b: bs, lt: a.lt(b), gt: a.gt(b), gte: a.gte(b) }); break;
    case 'maxn': cases.push({ op, a: as, x: 0, ...out(a.max(0)) }); break;
    case 'log10': if (a.m > 0) cases.push({ op, a: as, r: num(Decimal.log10(a)) }); break;
    case 'tonum': cases.push({ op, a: as, r: num(a.toNumber()) }); break;
  }
}
// Decimal.pow(number, number) as the cost formulas use it: growth^level.
for (let i = 0; i < 120; i++) {
  const x = pick([10, 1.07, 1.15, 1.5, 2, 3.7, 1 + rand(), 1 + rand() * 20]);
  const y = pick([Math.floor(rand() * 400), Math.floor(rand() * 40), rand() * 50, 0]);
  cases.push({ op: 'pow', x, y, ...out(Decimal.pow(x, y)) });
}

mkdirSync('crates/engine/tests/fixtures', { recursive: true });
writeFileSync('crates/engine/tests/fixtures/decimal.json', JSON.stringify(cases, null, 0).replace(/},{/g, '},\n{') + '\n');
console.log(`${cases.length} decimal cases`);
