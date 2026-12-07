// Generates crates/game/tests/fixtures/ratio_path.json: the Codex's ratio figures the Rust ratio_path must match.
// Run: npx vite-node scripts/fixtures/ratio_path.ts > crates/game/tests/fixtures/ratio_path.json
import { ratioPath } from '../../src/render/rosette';

console.log(JSON.stringify([[3, 2, 48], [5, 4, 30], [1, 1, 20], [7, 6, 64]].map(([a, b, s]) => ({ a, b, s, d: ratioPath(a, b, s) }))));
