/**
 * Loads the saves the Rust engine wrote (crates/engine/tests/fixtures/rust_saves.json) with the
 * TypeScript loader and checks they come back byte for byte, as JSON and as export strings.
 *
 * Run: npx vite-node scripts/fixtures/check-rust-saves.ts
 */
import { readFileSync } from 'node:fs';
import { serialize, deserialize, importString, exportString } from '../../src/engine/save';

const { saves } = JSON.parse(readFileSync('crates/engine/tests/fixtures/rust_saves.json', 'utf8')) as {
  saves: { name: string; save: string; export: string }[];
};
let bad = 0;
for (const sv of saves) {
  const problems: string[] = [];
  try {
    const s = deserialize(sv.save);
    if (serialize(s) !== sv.save) problems.push('reserialized save differs');
    if (exportString(s) !== sv.export) problems.push('export string differs');
    if (serialize(importString(sv.export)) !== sv.save) problems.push('imported save differs');
  } catch (e) {
    problems.push(`threw ${(e as Error).message}`);
  }
  console.log(`${sv.name.padEnd(12)} ${String(sv.save.length).padStart(7)} chars  ${problems.length ? 'FAIL: ' + problems.join('; ') : 'ok'}`);
  if (problems.length) bad++;
}
if (bad) {
  console.log(`${bad} of ${saves.length} Rust saves did not load identically in TypeScript`);
  process.exit(1);
}
console.log(`all ${saves.length} Rust saves load identically in TypeScript`);
