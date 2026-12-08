# Month-Long Pacing Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A full playthrough of Brass Heavens takes about a month of calendar time however the player plays, and the balance bot measures it in days.

**Architecture:** Both prestige layers pay for elapsed time at a rate set by the brightest chord: Starlight for every 15 minutes a Night lasts, Polestars for every day an Age lasts. The game clock, which also runs while the player is away (up to the mainspring), is therefore what paces the game, and the prices of Halls and Axioms are balance constants sized against measured Polestars a day. The bot plays daily sessions and spends the rest of each day in the game's own offline catch-up.

**Tech Stack:** Rust (`brass-engine`, `brass-game` on Leptos/WASM), Playwright.

**Spec:** `docs/superpowers/specs/2026-12-06-brass-heavens-design.md` §6.1 (local only; the pacing targets there are in tab-open hours and are replaced by the calendar targets below).

## Why the earlier sketch was not a plan

The Antimatter Dimensions mapping ("each layer is a wall, lower layers automate, requirements outgrow income") was right in spirit and unusable as written:

1. **It had no mechanism.** "Requirements outgrow income" assumes income grows smoothly. Here brightness is a step function of what is unlocked: with nothing new unlocked, ten times longer in a Night adds about 0.2 orders, and one Hall or Limit adds 10 to 30. Measured: Ages peaked at 10^50, 10^50, 10^66, 10^70, 10^105 within an hour each, while the bare start of those Ages was 10^15 to 10^38. Any brightness threshold is either trivial or a soft lock, which is what the record-based Starlight experiment showed.
2. **It measured the wrong clock.** Every target was in tab-open hours. A month is calendar time, and time away paid one capped Dawn however long it lasted, so a tab left open earned about 25 times what a player who checks in earned.
3. **It could not be tested.** The bot played one unbroken sitting.
4. **It did not fix the actual fault.** Ages 2 to 5 took 18, 7, 4 and 8 minutes because Precession paid in full at once and eleven purchases cost 123 Polestars in all.
5. **It ignored content.** Stretching 13 hours of content over a month without adding anything to do is a waiting game.
6. **It had no story for existing saves, and no success measure.**

## Design

- **Night:** Starlight = floor(rate × share), rate = 3·10^(0.1·(log B − 7)), share = Night length / 15 min, squared while under 1. A Night of any length pays for all of its time, online or away.
- **Age:** Polestars = floor(rate × Age length / 1 day), rate = ((log B of the Age − 24) / 4)^1.5. The Age clock runs with the game clock and restarts at Precession.
- **Prices (Polestars):** Glass 5, Jet 250, Gold 560; Duodecad 50, Eleventh Wheel 110, Sedecad 380, Thirteenth Wheel 150; Memory of Light 20, Perpetual Motion 30, Stellar Cartography 30, Sympathetic Strings 40. They live in `Econ` (`hallCosts`, `axiomCosts`), so the bot's `ECON` patch can move them.
- Nothing can soft-lock: both currencies accrue with time at any brightness above the floor.

### Measured (bot, `CADENCE` runs, new game)

| Player | Played | First Precession | Limit 12 | Limit 16 | Third Hall | Great Chord |
|---|---|---|---|---|---|---|
| 4 sessions of 20 min a day | 41 h | day 0.6 | day 3.3 | day 18.1 | day 21.3 | day 28.4 |
| 2 sessions of 10 min a day | 12 h | day 2.1 | day 4.1 | day 19.4 | day 23.1 | day 30.4 |
| 1 session of 15 min a day | 10 h | day 4.0 | day 8.0 | day 25.0 | day 28.0 | day 36.0 |

Before (same bot, one sitting): Great Chord at 12 h 53 min.

The table also shows what Stage 1 leaves open: playing four times as much finishes 7% sooner, and the waits for Sedecad and Gold are six to seven days with eight Vigils and tuning to fill them. Stage 2 exists for that.

## Global Constraints

- The TypeScript replay fixture cannot be regenerated. `crates/engine/tests/scenarios.rs` replays it under the rules it was recorded with: `starlight.full_night_sec = 0`, `polestar.full_age_sec = 0`, the old prices. Every new rule needs such a switch.
- No save version bump. A new save key is optional on load and written only when it holds something, so a save without it round-trips byte for byte (`typescript_saves_load_as_in_typescript`).
- UI text: numbers, events and static rule explainers only. No hints, no repeating toasts.
- Before a PR: `cargo fmt --all`, both `cargo clippy` lines of CI with `-D warnings`, `cargo test --workspace`, `npx playwright test --project=chrome`.
- Acceptance for any balance change: `CADENCE=4x20 OPENING=180 bot 1500`, `CADENCE=2x10 OPENING=120 bot 1500` and `CADENCE=1x15 OPENING=60 bot 1800` all end between day 24 and day 38.

## Review Focus

- A save from before this change has no Age clock: it loads with the clock at zero and keeps every Hall and Axiom already bought (`the_age_clock_is_saved_once_it_runs_and_a_bad_one_is_refused`).
- Away longer than the mainspring: the Age clock stops at the cap, like the Night's (`long_hidden_gap_is_capped_by_the_mainspring_and_segmented`).
- An Age minutes old cannot be precessed for nothing: no Polestar earned, no Precession (`an_age_pays_polestars_for_each_day_it_lasts`).
- A crafted `ageTime` (negative, text, infinite) is refused as a damaged save (same test as the first line).
- Auto-Dawn with a low threshold no longer takes the Dawn seconds into a Night: it waits for a full one (`crates/game/src/game.rs`, covered by `quiet.spec.ts`).

---

## Stage 1: the calendar is the clock (shipped with this plan)

### Task 1: Nights and Ages pay for their length

**Files:** `crates/engine/src/{state.rs,advance.rs,prestige.rs,save.rs}`, `crates/engine/src/content/economy.rs`, `crates/engine/tests/{prestige.rs,save.rs,advance.rs,scenarios.rs}`, `crates/engine/tests/fixtures/rust_saves.json`

**Interfaces:**
- Produces: `GameState::age_time: f64`; `prestige::{dawn_rate, night_share, polestar_rate, age_share, polestar_gain}`; `PolestarEcon::full_age_sec` (86400; 0 = pay in full at any length); save key `ageTime`.

- [x] Tests: `a_night_pays_starlight_for_its_length_and_less_than_its_share_under_fifteen_minutes`, `an_age_pays_polestars_for_each_day_it_lasts`, `the_age_clock_runs_with_the_machine_and_restarts_at_precession`, the save and offline-cap tests named under Review Focus.
- [x] Implement; pin the fixture replay to the old rules; refresh `rust_saves.json` with `UPDATE_FIXTURES=1`.

### Task 2: Hall and Axiom prices are balance constants, set for a month

**Files:** `crates/engine/src/content/{economy.rs,halls.rs,axioms.rs}`, `crates/engine/src/prestige.rs`, `crates/game/src/ui/panels/halls.rs`

**Interfaces:**
- Produces: `Econ::{hall_costs: Vec<f64>, axiom_costs: AxiomCosts}`; `prestige::{hall_cost(h: usize) -> f64, axiom_cost(id: &str) -> f64}`. `HallDef` and `AxiomDef` no longer carry a price.

- [x] Test `precession_halls_and_axioms_cost_polestars` with the new prices; implement; replay the fixture at the old prices.

### Task 3: The bot plays on a calendar

**Files:** `crates/engine/src/bin/bot.rs`

- [x] `CADENCE=NxM` (N sessions a day of M minutes, spread over 16 waking hours, the rest away through `catch_up` with the auto-buyers), `OPENING` (minutes of the first session), milestones in days, `VIGIL_PROBE` (how bright each Vigil gets from each Age's end).
- [x] The bot takes the Dawn when a full Night's Starlight lights the next star, and precesses when the Age's Polestars buy the next Hall or Axiom.

### Task 4: The game shows the rates

**Files:** `crates/game/src/ui/app.rs`, `crates/game/src/ui/panels/halls.rs`, `crates/game/src/game.rs`, `tests/e2e/firmament.spec.ts`

- [x] Dawn dialog: Starlight for every 15 minutes at this brightness, and the Night's length. Halls tab: Polestars a day and the Age's length. Auto-Dawn waits for a full Night.
- [x] e2e `the Halls tab shows the Polestars an Age earns a day and what Precession pays now`.

---

## Stage 2: Vigil ranks, so that playing well shortens the month

Each Vigil can be kept again at a harder goal. Rank 1 is today's Vigil and reward. Every rank after the first adds 4% to the Polestars an Age earns a day (32 ranks, up to ×2.28). A player who keeps them as they come within reach should finish in about three weeks; one who ignores them, in about five. Prices rise to keep the three acceptance runs in range with the bot keeping ranks.

### Task 5: Ranks in the engine

**Files:** `crates/engine/src/content/vigils.rs`, `crates/engine/src/{state.rs,save.rs,milestones.rs,prestige.rs}`, `crates/engine/tests/prestige.rs`

**Interfaces:**
- Produces: `VigilDef::goals: [f64; 5]` (`goals[0]` is today's `goal`); `GameState::vigil_ranks: Record<f64>` (save key `vigilRanks`, optional, omitted when empty; a Vigil in `vigils_done` with no entry is rank 1); `prestige::vigil_rank(s, id) -> usize`; `prestige::rank_bonus(s) -> f64` = 1 + 0.04 × ranks beyond the first, a factor of `polestar_rate`; `Econ::vigil_rank_bonus` (0.04; 0 for the fixture).
- Goals: for rank r ≥ 2, 90% (in log10, rounded down) of what `VIGIL_PROBE` reaches in two hours at the end of the stage that rank belongs to: rank 2 at the end of Age 1, rank 3 with Limit 12 and the 11-gear, rank 4 with Limit 16, rank 5 with Limit 16, the 13-gear and three Halls.

- [ ] Tests: reaching `goals[1]` under the rule raises the rank to 2 once; reaching `goals[3]` from rank 1 raises it to 4 in one Night; `polestar_rate` at 40 with three ranks beyond the first is 8 × 1.12; a save with `vigilRanks` round-trips and one without it loads as before.
- [ ] Implement in `after_segment` (the check that sets `vigils_done` today), emit the existing `GameEvent::Vigil` for each rank.

### Task 6: Ranks in the game and the bot

**Files:** `crates/game/src/ui/panels/vigils.rs`, `crates/game/src/ui/panels/halls.rs`, `crates/engine/src/bin/bot.rs`, `tests/e2e/`

- [ ] Vigils tab: rank kept (of 5), the next goal, and the standing rule "Each rank after the first: Polestars +4%". Halls tab: the rate shown includes the bonus.
- [ ] Bot: once a Night, begin the Vigil whose next goal is furthest below what the last probe of that Vigil reached; give up after an hour.
- [ ] Reprice with the acceptance runs; record the new table here.

## Stage 3: a use for Starlight after the Firmament is lit

Starlight now piles up unspent from the second Age on. Add one repeatable star, bought with Starlight at a price that multiplies each time and reset at Precession, so that every check-in buys something and brightness climbs within an Age. Decide its effect after Stage 2 has playtest data: the candidates are all Lumen ×10 a level, or one mastery level for every resonance a level.
