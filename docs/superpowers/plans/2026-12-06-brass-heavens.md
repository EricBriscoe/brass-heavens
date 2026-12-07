# Brass Heavens Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build the complete game described in the spec (Acts I–V, ending included) as a static web app and deploy it to a Cloudflare `workers.dev` URL for friend playtesting.

**Architecture:** A deterministic TypeScript engine (`src/engine`) owns all rules and mutates one `GameState` object; it never touches the DOM or the clock. Income over any span uses the closed-form Möbius formula (spec 12.2) computed in log10 doubles and converted to `Decimal` only for Lumen. A Svelte 5 UI reads the state at 10 Hz; Canvas 2D draws the orrery, rosettes, Ephemeris and sky; Web Audio plays the chimes.

**Tech Stack:** TypeScript (strict), Vite, Svelte 5, Canvas 2D, Web Audio, `break_infinity.js`, `lz-string`, Vitest, Playwright (system Chrome), Wrangler (Workers static assets).

**Spec:** `docs/superpowers/specs/2026-12-06-brass-heavens-design.md`

## Global Constraints

- No server, no accounts, no network calls at runtime. Static `dist/` only.
- Engine files never read `Date.now()`, `Math.random()`, `window` or `document`; time and seeds are passed in.
- Every balance number lives in `src/engine/content/*.ts`.
- No daily streaks, timed events, or click-speed rewards. Crank = exactly 1 beat per click.
- Every changing number uses tabular numerals; every control is a DOM element reachable by keyboard.
- Flashes never exceed 3 per second; reduced-motion removes them.
- Sound starts muted until the player accepts the one-time prompt.
- Original names and art only.
- Initial download < 300 kB gzipped.

## Review Focus

1. **Laptop asleep / tab hidden for hours.** Expected: on return the game catches up exactly like offline (capped by the mainspring), shows the Almanac, and never freezes the page. → test `advance.test.ts › long hidden gap is capped and segmented`.
2. **Garbage or old save / bad import string.** Expected: the current save is never overwritten by a failed import; a corrupt primary save falls back to the newest valid backup. → tests in `save.test.ts`.
3. **Two tabs open at once.** Expected: the second tab shows "The orrery is running in another tab" and does not autosave over the first. → `tablock.ts` with a unit test on the lock logic.
4. **Invalid draft** (duplicate period, Vigil rule broken, gear not unlocked). Expected: Engage is disabled and the reason is shown; nothing silently resets. → `actions.test.ts › validateDraft reasons`.
5. **Astronomic numbers.** LCM > 2^53 must display "never" and contribute nothing; Lumen past 1e308 must format and compare correctly; no `NaN` anywhere. → `tuning.test.ts › huge lcm`, `format.test.ts`.

---

### Task 1: Scaffold and the closed-form core

**Files:** `package.json`, `vite.config.ts`, `tsconfig.json`, `svelte.config.js`, `index.html`; create `src/engine/math.ts`, `src/engine/resonance.ts`, `src/engine/tuning.ts`; test `tests/tuning.test.ts`.

**Interfaces — Produces:**
- `gcd(a,b)`, `lcmSafe(a: number, b: number): number` (returns `Infinity` above 2^53).
- `ratioKey(p: number, q: number): {a: number, b: number, key: string}`; `resonancesAtLimit(N): ResDef[]` where `ResDef = {key, a, b, tier, name}`; `RES_INDEX: Map<string, number>` over all 79 (Limit 16).
- `compileOrrery(input: OrreryInput): Compiled` with `OrreryInput = {periods: number[], logMasses: number[], strength: (key) => number, limit: number, logG: number, jetOnly?: boolean, cometMult?: number}` and `Compiled = {n, K /*log10 scale*/, fRel, gRel, gRelComet, L: Float64Array, resBits: Uint32Array[], pairRes: {i,j,key,lcm}[], fullL, avgPerBeat (log10), logFull}`.
- `payoutOver(c: Compiled, b0: number, b1: number, comet: boolean): {log10: number, rel: number}` and `brightestIn(c, b0, b1, comet): number /*log10, -Infinity if none*/`.

- [ ] Step 1: tests — closed form equals brute force over 300 random tunings (rel err < 1e-9); `resonancesAtLimit` counts 5, 11, 21, 31, 45, 79 for N = 4, 6, 8, 10, 12, 16; spec 5.7 worked example pays 555 × 1.5⁵ at beat 12; tuning with lcm > 2^53 yields `L = Infinity` and zero contribution.
- [ ] Step 2: run, see fail. Step 3: implement (log-space f, Möbius transform, BigInt LCM). Step 4: run, pass.

### Task 2: State, content, economy, actions, saves

**Files:** `src/engine/state.ts`, `src/engine/content/{spheres,economy,firmament,vigils,axioms,halls,names}.ts`, `src/engine/derived.ts`, `src/engine/actions.ts`, `src/engine/save.ts`, `src/app/format.ts`; tests `tests/actions.test.ts`, `tests/save.test.ts`, `tests/format.test.ts`.

**Interfaces — Produces:**
- `newGame(seed: number): GameState`; `GameState` per spec 12.3 (see `state.ts` doc comments).
- `derived.ts`: `tempo(s)`, `limit(s)`, `primes(s)`, `depthCap(s)`, `logMass(s, hall, i)`, `offlineCapSec(s)`, `logG(s)`, `costOf(s, item): Decimal`.
- `actions.ts`: `crank(s)`, `buy(s, item: BuyItem): boolean`, `buyMax(s, item)`, `setGear(s, hall, sphere, slot, prime)`, `toggleMount(s, hall, sphere)`, `validateDraft(s): string[]`, `engage(s)`, `queueEngage(s, on)`.
- `save.ts`: `serialize(s): string`, `deserialize(str): GameState` (runs migrations, throws on invalid), `exportString(s)`, `importString(str)`.
- `format.ts`: `fmt(x: Decimal | number, notation)`, `fmtTime(sec)`.

- [ ] Tests: costs and masses match spec section 7 table; `validateDraft` returns a reason for duplicate periods, locked prime, Vigil break; `engage` resets beat to 0; save round-trips; garbage import throws and leaves state untouched; `fmt` of `1e400` and `0` and `NaN`-guard.

### Task 3: Time — `advance`

**Files:** `src/engine/advance.ts`, `src/engine/comets.ts`, `src/engine/syzygy.ts`, `src/engine/events.ts`; test `tests/advance.test.ts`.

**Interfaces — Produces:** `advanceTime(s, seconds, opts?: {offline?: boolean, maxSegments?: number}): AdvanceReport` (`{lumen, gcs, comets, discoveries: string[], levelsGained, syzygies, segments}`); `advanceBeats(s, beats)`; `cometsBetween(s, t0, t1)`; event queue `s.events` drained by UI.

- [ ] Tests: one span equals many small spans (Lumen within 1e-9, Insight exact); queued engage fires exactly on the Grand Conjunction beat; comet window pays ×5 only on conjunctions; Syzygy correction equals brute force over 3 Halls; long hidden gap segmented to ≤ 2000 and capped.

### Task 4: Prestige layers and the ending

**Files:** `src/engine/prestige.ts`; tests `tests/prestige.test.ts`.

**Interfaces — Produces:** `dawnGain(s): number`, `canDawn(s)`, `dawn(s)`, `buyNode(s, id)`, `startVigil(s, id)`, `polestarGain(s)`, `precess(s)`, `buyHall(s, id)`, `buyAxiom(s, id)`, `greatChordCoverage(s): {covered: Set<string>, total: 79}`.

- [ ] Tests: Starlight formula (1e9 → 2, 3.8e9 → 4); Dawn resets/keeps per spec 6.3; Precession keeps Automaton nodes and Codex; Vigil reward granted once at goal; the harmonic-series tuning across four Halls triggers `s.ended`.

### Task 5: Harmonist

**Files:** `src/engine/harmonist.ts`, `src/app/harmonist.worker.ts`; test `tests/harmonist.test.ts`.

**Interfaces — Produces:** `searchTuning(input: SearchInput, budget: number, rng): {periods: number[], score}`, `suggestOneChange(s, hall): {sphere, period, gain} | null`. Goals: `'income' | 'bright' | {insight: key}`; `maxCycleBeats` cap.

- [ ] Tests: finds `[2,3,6]` for 3 spheres, primes {2,3}, depth 2; level-II budget finds ≥ 95% of the exhaustive best on the spec 5.8 Limit-6 case.

### Task 6: Balance bot

**Files:** `sim/bot.ts`. Runs the real engine with a greedy buyer + Harmonist + Dawn/Precession rules and prints milestone times against spec 6.1. Tune `content/*` until Night 1 lands in band and Acts III–IV are within ×2 of target.

### Task 7: UI shell and loop

**Files:** `src/main.ts`, `src/app/game.svelte.ts` (loop, autosave, offline, tab lock), `src/app/tablock.ts`, `src/app/App.svelte`, `src/app/components/*.svelte` (TopBar, Workbench, Works, Codex, Firmament, Vigils, Halls, Journal, Stats, Settings, Almanac, Modal, Toasts), `src/app/style.css`.

- [ ] Smoke: `npm run dev`, crank → Lumen 1, buy Mainspring, reload keeps state.

### Task 8: Canvas

**Files:** `src/render/{orrery,rosette,ephemeris,sky,plate}.ts`. Orrery rings and spheres, cached rosette, high-tempo rings, flashes with ≤3/s cap and reduced-motion; Ephemeris strip with comet windows and ghost GC marker; star sky; Engrave Plate PNG export.

### Task 9: Audio

**Files:** `src/audio/audio.ts`. `audio.enable()`, `audio.setVolume(v)`, `audio.onBeats({tempo, beatStart, beats, periods per hall})`. Bells ≤ 12 voices, drone crossfade > 8 chimes/s, GC strike, compressor limiter.

### Task 10: Journal, Codex, ending

**Files:** `src/engine/content/journal.ts` (≈30 pages with trigger predicates), Codex and Ending components.

### Task 11: Release pass

Phone layout, accessibility (live region, text table mirror of canvas), PWA manifest + service worker, Playwright smoke `tests/e2e/smoke.spec.ts` against `vite preview` with system Chrome.

### Task 12: Deploy

**Files:** `wrangler.jsonc` (Workers static assets from `dist/`). `npm run build && npx wrangler deploy` to a `workers.dev` URL; verify the live URL loads and saves.

---

## Addendum: playtest analytics and replays (spec section 16)

Global Constraint "no network calls at runtime" is lifted for `/api/*` on the game's own origin. Everything else stands.

### Task 13: Replayable commands

**Files:** `src/engine/commands.ts`; test `tests/commands.test.ts`; UI call sites move from `G.act(closure)` to `G.do(command)`.

**Interfaces — Produces:** `type Command` (discriminated union on `c`: buy, buyMax, setGear, setDraftPeriod, toggleMount, engage, queueEngage, resetDraft, crank, dawn, startVigil, buyNode, precess, buyHall, buyAxiom, applyPeriods, auto, buyAllMass); `applyCommand(s, cmd): boolean`.

- [ ] Tests: applying a recorded command list to a fresh game gives the same state as calling the engine directly; unknown or malformed commands return false and change nothing.

### Task 14: Telemetry client

**Files:** `src/app/telemetry.ts`; test `tests/telemetry.test.ts`.

**Interfaces — Produces:** `createRecorder({send, now, store})` with `record(kind, data)`, `flush()`, `snapshot(reason, save)`; batching ≤ 256 KB, retry with backoff, drop oldest beyond 2 MB queued; `enabled` follows the player's setting.

- [ ] Tests: batches split under the size cap; a failed send is retried and nothing is lost; disabled recorder sends nothing.

### Task 15: Worker API and D1

**Files:** `worker/index.ts`, `worker/schema.ts`, `migrations/0001_init.sql`, `wrangler.jsonc`; test `tests/worker.test.ts` (validation), e2e via `wrangler dev`.

- [ ] Tests: oversize, malformed and wrong-type records are rejected; admin endpoints refuse a missing or wrong token.

### Task 16: Admin dashboard and replay

**Files:** `admin/index.html`, `src/admin/*`; sandbox mode in `src/app/game.svelte.ts` (`?sandbox`).

- [ ] e2e: a played session appears in the admin players list; its replay renders and scrubs; "Open in sandbox" loads the snapshot without saving.

### Task 17: Deploy with analytics

`wrangler d1 create`, `d1 migrations apply --remote`, `secret put ADMIN_TOKEN`, deploy; verify a live session is ingested and visible in the live admin.
