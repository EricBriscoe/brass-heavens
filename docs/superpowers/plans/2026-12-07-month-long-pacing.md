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
- **Vigil ranks (Stage 2):** every Vigil can be kept again at a harder goal, to rank 5. Each rank after the first adds 4% to the Polestars an Age earns a day (32 ranks, up to ×2.28). This is what makes playing well shorten the month.
- **Prices (Polestars), with Stage 2:** Glass 5, Jet 470, Gold 1050; Duodecad 70, Eleventh Wheel 200, Sedecad 700, Thirteenth Wheel 270; Memory of Light 30, Perpetual Motion 45, Stellar Cartography 45, Sympathetic Strings 70. They live in `Econ` (`hallCosts`, `axiomCosts`), so the bot's `ECON` patch can move them. (Stage 1 shipped them at Jet 250, Gold 560; 50, 110, 380, 150; 20, 30, 30, 40.)
- Nothing can soft-lock: both currencies accrue with time at any brightness above the floor.

### Measured (bot, `CADENCE` runs, new game)

Stage 1 (no ranks, Stage 1 prices):

| Player | Played | First Precession | Limit 12 | Limit 16 | Third Hall | Great Chord |
|---|---|---|---|---|---|---|
| 4 sessions of 20 min a day | 41 h | day 0.6 | day 3.3 | day 18.1 | day 21.3 | day 28.4 |
| 2 sessions of 10 min a day | 12 h | day 2.1 | day 4.1 | day 19.4 | day 23.1 | day 30.4 |
| 1 session of 15 min a day | 10 h | day 4.0 | day 8.0 | day 25.0 | day 28.0 | day 36.0 |

Before (same bot, one sitting): Great Chord at 12 h 53 min. In Stage 1, playing four times as much finished only 7% sooner, and the waits for Sedecad and Gold were six to seven days with eight Vigils and tuning to fill them.

Stage 2 (Vigil ranks, Stage 2 prices):

| Player | Played | First Precession | Limit 12 | Limit 16 | Third Hall | Great Chord |
|---|---|---|---|---|---|---|
| 4 sessions of 20 min a day, every rank kept | 35 h | day 0.6 | day 3.1 | day 16.6 | day 19.1 | day 24.1 |
| 2 sessions of 10 min a day, every rank kept | 11 h | day 1.4 | day 4.4 | day 19.1 | day 21.1 | day 27.4 |
| 1 session of 15 min a day, every rank kept | 9 h | day 3.0 | day 7.0 | day 24.0 | day 27.0 | day 34.0 |
| 2 sessions of 10 min a day, each Vigil kept once (`NO_RANKS`) | 15 h | day 1.4 | day 4.4 | day 25.1 | day 29.1 | day 39.4 |

What each Vigil reaches within its rule in two hours (`VIGIL_PROBE`, log10), which the rank goals are nine tenths of:

| Stage | Silence | Three | Still Hand | Long Count | Fog | Strangers | Comet | Lead |
|---|---|---|---|---|---|---|---|---|
| End of the first Age (10^48) | 27 | 15 | 50 | 48 | 48 | 24 | 49 | 41 |
| Limit 12 (10^65) | 31 | 28 | 64 | 64 | 65 | 29 | 65 | 52 |
| 11-gear (10^82) | 43 | 30 | 81 | 70 | 83 | 42 | 83 | 66 |
| Limit 16 (10^92) | 49 | 25 | — | 87 | 91 | 43 | 89 | 71 |

(The Still Hand column is from the acceptance runs, after the bot learned to spend its three Engages at 5, 15 and 25 minutes.)

## Global Constraints

- The TypeScript replay fixture cannot be regenerated. `crates/engine/tests/scenarios.rs` replays it under the rules it was recorded with: `starlight.full_night_sec = 0`, `polestar.full_age_sec = 0`, the old prices. Every new rule needs such a switch.
- No save version bump. A new save key is optional on load and written only when it holds something, so a save without it round-trips byte for byte (`typescript_saves_load_as_in_typescript`).
- UI text: numbers, events and static rule explainers only. No hints, no repeating toasts.
- Before a PR: `cargo fmt --all`, both `cargo clippy` lines of CI with `-D warnings`, `cargo test --workspace`, `npx playwright test --project=chrome`.
- Acceptance for any balance change: `CADENCE=4x20 OPENING=180 bot 1500`, `CADENCE=2x10 OPENING=120 bot 1500` and `CADENCE=1x15 OPENING=60 bot 1800` end, on the mean of seeds 1 to 5 (`SEED`), between day 21 and day 36, and `NO_RANKS=1 CADENCE=2x10 OPENING=120 bot 1800` by day 42.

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

## Stage 2: Vigil ranks, so that playing well shortens the month (shipped)

Each Vigil can be kept again at a harder goal. Rank 1 is the old Vigil and reward. Every rank after the first adds 4% to the Polestars an Age earns a day.

### Task 5: Ranks in the engine

**Files:** `crates/engine/src/content/{vigils.rs,economy.rs}`, `crates/engine/src/{state.rs,save.rs,milestones.rs,derived.rs,prestige.rs,automation.rs}`, `crates/engine/tests/{prestige.rs,save.rs,review_fixes.rs,scenarios.rs}`

**Interfaces:**
- Produces: `VigilDef::goals: [f64; MAX_RANK]`; `GameState::vigil_ranks: Record<f64>` (save key `vigilRanks`, optional, omitted when empty, values 2 to 5; a Vigil in `vigils_done` with no entry is rank 1); `derived::{vigil_max_rank() -> f64, vigil_rank(s, id) -> f64, vigil_next_goal(s, id) -> Option<f64>, rank_bonus(s) -> f64}`; `Econ::{vigil_max_rank (5; 1 for the fixture), vigil_rank_bonus (0.04)}`. `polestar_rate` includes `rank_bonus`.
- Goals (log10): Silence 9, 24, 28, 38, 44; Three 8, 13, 20, 24, 27; Still Hand 12, 33, 45, 58, 66; Long Count 14, 42, 54, 60, 76; Fog 12, 43, 58, 73, 81; Strangers 10, 21, 26, 37, 40; Comet 13, 43, 58, 73, 80; Lead 9, 36, 46, 58, 63.

- [x] Tests: `vigils_kept_past_the_first_goal_gain_ranks`, `each_vigil_rank_after_the_first_adds_four_percent_to_an_ages_polestars`, `vigil_ranks_are_saved_once_there_are_any_and_bad_ones_are_refused`, `review_3_auto_dawn_waits_while_a_vigil_is_unkept` (Auto-Dawn stays out of a Vigil with ranks left).
- [x] Implement in `after_segment`: every rank the Night's best chord within the rule has reached, at once, one `GameEvent::Vigil`.

### Task 6: Ranks in the game and the bot

**Files:** `crates/game/src/ui/panels/vigils.rs`, `crates/game/src/ui/app.rs`, `crates/engine/src/bin/bot.rs`, `tests/e2e/vigils.spec.ts`

- [x] Vigils tab: rank kept (of 5), the next goal, and the standing rule. The Halls tab rate includes the bonus. The toast for a rank names it.
- [x] Bot: begins the Vigil whose next rank looks surest once the Firmament is relit, judged from what that Vigil reached last time; leaves it when no further rank is near; a Precession that buys something comes first. `NO_RANKS` keeps each Vigil once.
- [x] Repriced with the acceptance runs (tables above).

## Stage 3: the Zenith, and a balance audit (shipped)

**How each element was measured.** The bot plays the 2×10 persona on five seeds (`SEED`), with the element left unbought (`BAN`) or its size changed (`ECON`); the difference in the day the game ends is its worth. One run is good to about ±2 days, five to about ±0.5. `ABLATE` gives a second view: how much dimmer a fresh Night is without each element.

| Element | Worth (days of a 22-day game) | Verdict |
|---|---|---|
| Starlight after the first Age | 0: one Night paid for the whole Firmament | **Fixed:** the Zenith |
| The Zenith | 2.7 | new |
| Memory of Light, Perpetual Motion, Sympathetic Strings, Stellar Cartography | together cost more than they returned | **Fixed:** cheaper; Cartography now slows the Zenith's price |
| Stronger Springs I–III | 1.9 | fine |
| Comet stars | 0.9 | fine |
| Heavy Metals I–III and Assay | about 5 | fine |
| Long Mainsprings | about 10 for a twice-a-day player | fine |
| Overtones | about 3 | fine |
| Attunements | about 2 | fine |
| Fog's reward | 2 | fine |
| Strangers' reward | 0.6 | fine (tens of orders in one Night at Limit 16, but no more in days) |
| Three, Still Hand, Long Count, Comet rewards | under 0.5 order of brightness each | **Raised:** mass ×5, Tempo ×2, +2 brightness, comets ×5 |
| Limit 16 before the 11-gear | 3 days slower | the order is a real choice |
| Hall of Jet's ×10 | 0 (×1 and ×10 end the same day) | **Raised** to ×10^10: 0.5 day off the last stretch. Two Halls already sound every resonance in a Syzygy, so a third adds only mass |
| Hall of Gold | not measurable: it is the last purchase and opens the ending | left |

**The Zenith.** Opens with The Pole. Level n costs 2,000 × 2^n Starlight (×1.7 a level with Stellar Cartography); each level makes every chord ×2 brighter outside a Vigil; Precession resets it. Save key `zenith` (optional). Command `raiseZenith`.

**Prices (Polestars) now:** Glass 5, Jet 830, Gold 1500; Duodecad 100, Eleventh Wheel 240, Sedecad 750, Thirteenth Wheel 540; Memory of Light 20, Perpetual Motion 20, Sympathetic Strings 55, Stellar Cartography 65. Sedecad came down and the purchases after it went up so that no Age is much longer than its neighbours: the twice-a-day bot's Ages last 1.4, 3.7, 4.0, 5.3, 3.3, 4.0 and 4.0 days (Sedecad's was 6.0 and the one after it 1.0).

**Measured (five seeds each):** 4×20 day 21.8; 2×10 day 26.5; 1×15 day 35.0.

The bot also plays better than it did for Stage 2 (it retunes at each session, does not end an Age for a small purchase, and buys the Axioms in a better order), which by itself took about four days off its game.

## Stage 4: every element measured, and a Polestar rule that lets the small ones count (shipped)

**What the full audit showed.** With each star (or chain of stars), Axiom and Vigil reward left out in turn, a third of them changed the ending day by nothing: springs, Attunements, comet stars, Deep Trains, Head Starts, and the rewards of Silence, Long Count, Fog and Comet. The cause was the Polestar formula, ((B − 24) / 4)^1.5: at a chord of 10^100, ten times brighter paid about 2% more, so only spheres, gears and Limits mattered.

**The rule now.** An Age earns 8 Polestars a day at a chord of 10^40 and ten times that for every 30 orders brighter (`PolestarEcon::{exp_at, exp_rate, exp_div}`); one order is worth about 8% at every stage.

**Other changes.** Each Deep Trains star: all mass ×10. Hall of Gold: mass ×10^10 (×100 and ×1 ended on the same day). Sympathetic Strings: Insight ×10. The Long Count: +1 brightness for Starlight and the Zenith at a quarter of the price. The Zenith's price grows ×4 a level (×3 with Stellar Cartography): at ×2 the game took twice as long without it.

**Prices (Polestars):** Glass 5, Jet 45,000, Gold 300,000; Duodecad 170, Eleventh Wheel 600, Sedecad 2,700, Thirteenth Wheel 14,000; Memory of Light 20, Perpetual Motion 20, Sympathetic Strings 150, Stellar Cartography 300.

**Worth of each element** (days later when left out; 2×10 persona; three seeds, six for the rows marked *; about ±1.5 and ±0.6):

| Element | Days |
|---|---|
| 5-gear, 7-gear, spheres 7 to 9, Apprentice, Journeyman | the game does not finish in 60 days |
| Limit 8 and up (Octonary, Decad, Overtones) | +29 |
| Vigil Gate (all Vigils and ranks) | +20 |
| Overtones | +17 |
| Tenth sphere | +17 |
| The Zenith | +16 |
| Heavy Metals II, III and Assay | +7.7 |
| Deep Trains (mass bonus)* | +5.5 |
| Assay | +4.0 |
| Lead's reward | +3.7 |
| Strangers' reward | +3.3 |
| Comet stars | +2.9, +0.7* with the bot catching comets |
| Hall of Gold's mass, bought before Jet* | +2.7 |
| Hall of Jet's multiplier* | +2.6 |
| Three's reward* | +2.2 |
| Silence's reward | +2.2 |
| Decad | +2.2 |
| Fog's reward | +2.1 |
| Memory of Light | +2.1 |
| Stellar Cartography | +2.0 |
| Attunements | +1.6 |
| Still Hand's reward | +1.6 |
| Heavy Metals III* | +1.3 |
| Long Mainspring I | +1.1 |
| Long Count's reward* | +1.1 |
| Stronger Springs* | +0.9 |
| Brighter Comets* | +0.7 |
| Sympathetic Strings* | +0.6 |
| Comet-catcher*, The Comet's reward* | +0.4 |
| Longer Tails* | +0.1 |
| Head Starts, Auto-Dawn, Long Mainspring II and III, Perpetual Motion | 0 for this player: they save clicks or cover absences longer than hers |

Orders: Gold before Jet at the listed prices is 6 days slower; Jet before the 13-gear 1 day slower; Limit 16 before the 11-gear was 3 days slower under the old rule.

**Measured (five seeds each):** 4×20 day 22.4 (17.6 to 28.3); 2×10 day 25.3 (23.1 to 28.4); 1×15 day 35.4 (34 to 37). The steeper rule makes luck and tuning count for more: whether the Halls align for a Syzygy in the last Ages moves the ending by days.

**Bot.** It now leaves the machine tuned for its brightest chord when a session ends (`LEAVE_INCOME` restores the old habit) and times chords into comets. `scratchpad/audit.py` in the session that did this ran the table; the method is `BAN`, `ECON` and `SEED` as above.

## Stage 5: the elements Stage 4 left flat (shipped)

**Comets.** A comet's multiplier applied only inside its 3-second window, which the Age's brightest chord almost never hit. With the Comet-catcher, once a conjunction lands in a comet every chord takes the comet's multiplier for the rest of the Night (`flags.cometNight`, cleared at Dawn). Longer Tails also multiplies comets ×10; Brighter Comets makes the base 100 instead of 5.

**Sympathetic Strings:** Insight ×1,000 in a Syzygy (×10 measured nothing).

**The Zenith:** each level ×1.5 instead of ×2. Its "+16 days" was the bot: with the Zenith banned it had nothing to spend Starlight on and stopped taking Dawns. With the bot buying it and its effect switched off (`logGain` 0), it is worth 3.7 days.

**Prices (Polestars):** Jet 100,000, Gold 650,000, Eleventh Wheel 900, Sedecad 4,000, Thirteenth Wheel 28,000.

**Measured** (days later when left out; 2×10, six seeds, about ±0.6, unless a player is named):

| Element | Days |
|---|---|
| Comet stars together | +8.1 |
| Longer Tails and Brighter Comets | +6.2 |
| Comet-catcher | +4.5 |
| The Zenith's effect | +3.7 |
| Sympathetic Strings | +3.2 |
| Brighter Comets | +2.4 |
| The Comet's reward | +1.1 |
| Long Mainspring II and III, once-a-day player | +2.0 |
| Perpetual Motion, player away four extra days in every three (`AWAY=3:96`) | +2.6 |
| Perpetual Motion and Long Mainspring III, same player | +7.5 |
| Head Starts | +1.2 (2×10), +0.7 (4×20) |
| Auto-Dawn | not measurable: it acts only while the game is open, and the bot closes it |

**Length (ten seeds each):** 4×20 day 22.6 (18.5 to 25.3); 2×10 day 25.5 (22.4 to 28.4); 1×15 day 37.1 (33 to 44).

### Full audit at the shipped numbers

2×10 player, four seeds, base day 24.7; one row is good to about ±1.5 days, so rows under 2 are "small", not ranked.

| Left out | Days later |
|---|---|
| 5-gear, spheres 7 to 8, Vigil Gate | does not finish in 60 days |
| Apprentice, Journeyman | does not finish (one seed in four does, after day 47) |
| Spheres 9 and 10 | +24 |
| Limits 8 and up | +22 |
| Overtones | +11 |
| Comet stars together | +11 |
| Tenth sphere | +10 |
| Heavy Metals II, III and Assay | +9.5 |
| Attunements | +9.2 |
| Deep Trains' mass | +7.1 |
| Assay | +7.0 |
| Lead's reward | +5.6 |
| Longer Tails and Brighter Comets | +5.4 |
| Comet-catcher | +5.1 |
| Long Mainsprings I to III | +4.6 |
| Sympathetic Strings | +4.5 |
| Brighter Comets | +4.4 |
| Stronger Springs II and III | +4.4 |
| Fog's reward | +4.2 |
| The Zenith's effect | +3.7 (six seeds), +8.5 (these four) |
| Silence's reward | +3.6 |
| Long Count's reward, The Comet's reward | +3.4 |
| Decad | +3.0 |
| Stellar Cartography | +2.6 |
| Memory of Light | +2.3 |
| Jet's multiplier, Strangers' reward | +2.0 |
| Head Starts | +1.9 here; +0.7 daily; between −3.7 and +0.7 for 4×20 |
| Three's reward | +1.4 |
| Still Hand's reward | +1.1 |
| Gold's mass (Gold bought before Jet) | +0.9 |
| Heavy Metals III, Stronger Spring III | +0.4 |
| Long Mainspring III, Perpetual Motion | 0 here; +1.6 and +0.2 away two days in five; +6.0 and +1.3 away four in three |
| Auto-Dawn | 0: the bot closes the game, and it acts only while the game is open |

Orders: Jet before the 13-gear +6.9; Gold before Jet +6.4; Gold before the 13-gear does not finish.

## Stage 6: the ending has a brightness bar, so the last Hall's rule counts (shipped)

**What was wrong.** Twelve seeds with Gold's mass switched off ended on exactly the same days as with it on. Gold is bought last, the Great Chord needed only one sphere in Jet and one in Gold, and the game ended within hours of buying Gold at about 10^151. Gold's spheres were also lighter than the other Halls': the multiplier only registers from about ×10^20.

**The rule now.** The Great Chord ends the game only at 10^195 or brighter (`Econ::great_chord_log`). With every sphere mounted and Gold at ×1 it sounds at about 10^191; with Gold's mass at ×10^20 (`gold_mass_mult`), about 10^202. The last stage after the final Precession takes about a day.

**Measured (2×10, twelve seeds for the first four rows, eight for the rest):**

| Left out or switched off | Days later |
|---|---|
| The Zenith's effect | +6.0 |
| Gold's mass (×1 or ×10^10 instead of ×10^20) | +4.1 |
| Heavy Metals III | +1.6 |
| Stronger Spring III | +1.3 |
| Head Starts | +1.1 |

**Length (eight seeds):** 4×20 day 22.1 (16.3 to 26.5); 2×10 day 25.3 (22.1 to 30.1); 1×15 day 35.0 (31 to 40).

**Bot.** It builds the final chord with every sphere it owns (`ENDGAME_MIN` for the bare one) and buys all spheres in every Hall by default.

**Auto-Dawn** has no effect on pace by construction: Starlight is paid in proportion to a Night's length, so several Nights taken automatically earn what one long Night does. It saves the click for a player who leaves the game open.

## Stage 7: Auto-Dawn pays (shipped)

Starlight is paid in proportion to a Night's length, so Dawns taken automatically earned what one long Night did: Auto-Dawn had no effect on pace. Owning it now doubles the Starlight of every Dawn (`Econ::auto_dawn_starlight`). Twelve seeds, 2×10: day 24.2 with it, 26.3 without (+2.1).

**Length (twelve seeds each):** 4×20 day 23.2 (18.3 to 34.6, median 21.6); 2×10 day 24.2 (22.1 to 29.1); 1×15 day 33.2 (31 to 36). The acceptance band is on the means (day 21 to 36); a single game of the most active player can end as early as day 18.

## Final audit, every row from the shipped build

Six seeds a row, about ±1 day. 2×10 player (base day 23.0) unless the row names another: "daily" is 1×15 (base 33.7), "active" 4×20 (base 23.6), "away4" is away four extra days in every three (base 43.4). "no X" leaves the star or Axiom unbought; "off" and "x1" switch an effect off while the bot plays the same way.

| Row | Days later |
|---|---|
| no seventh | does not finish in 62 days |
| no overtones | does not finish in 62 days |
| no octonary+ | does not finish in 62 days |
| no s8-10 | does not finish in 62 days |
| no s7-10 | does not finish in 62 days |
| no journeyman+ | does not finish in 62 days |
| no apprentice+ | does not finish in 62 days |
| no a.vigil | does not finish in 62 days |
| no zenith | does not finish in 62 days |
| gold before p13 | does not finish in 62 days |
| no s9-10 | +20.1 |
| no heavy2+ | +11.2 |
| no comet+ | +11.0 |
| gold before jet | +10.5 |
| no sympathy | +10.2 |
| no a.comet | +9.7 |
| no long1-3 | +9.1 |
| no assay | +8.8 |
| no s10 | +7.9 |
| deep mass off | +7.9 |
| no tails+ | +7.8 |
| jet before p13 | +7.8 |
| no attune1-3 | +7.3 |
| zenith x1 | +7.0 |
| away4 no long3,perp | +6.9 |
| reward lead off | +5.6 |
| no bright | +5.4 |
| reward strangers off | +4.7 |
| no decad | +4.5 |
| no deep3 | +4.4 |
| away4 no perpetual | +4.3 |
| daily no long2-3 | +4.2 |
| no spring2-3 | +3.8 |
| no spring1-3 | +3.8 |
| reward comet off | +3.8 |
| daily no head1-2 | +3.7 |
| no head1-2 | +3.3 |
| reward fog off | +3.3 |
| no head2 | +2.8 |
| no deep2-3 | +2.7 |
| no deep1-3 | +2.6 |
| reward silence off | +2.4 |
| reward still off | +2.3 |
| no spring3 | +2.2 |
| jet x1 | +2.1 |
| reward three off | +2.0 |
| reward long off | +1.9 |
| no attune2-3 | +1.8 |
| no attune3 | +1.7 |
| no a.dawn | +1.5 |
| gold x1 | +1.4 |
| no heavy3 | +1.2 |
| no perpetual | +1.1 |
| no memory | +0.8 |
| no cartography | +0.6 |
| daily no a.dawn | +0.5 |
| no long3 | +0.0 |
| no long2-3 | +0.0 |
| active no head1-2 | -3.1 |

Reading it: nothing optional outweighs the core spheres, gears and Limits. The two rows at zero, the longer Mainsprings for a twice-a-day player, are absence cover and show up in the daily and away4 rows. "active no head1-2" is inside that player's noise (their games spread from day 18 to 35); the 2×10 and daily rows put Head Starts at about +3. "no zenith" is the bot, which stops taking Dawns with nothing to spend Starlight on; "zenith x1" is the Zenith's own worth. Memory of Light and Stellar Cartography average +1.5 and +1.2 over the four sweeps that measured them.

## Stage 8: the late prices raised so the most active player takes three weeks (shipped)

Twenty-four seeds of the 4×20 player on the Stage 7 build: mean day 21.9, median 21.2, eleven games under day 21. Head Starts measured 0.0 for that player on the same seeds (day 21.9 with and without), so the earlier −3.1 was noise.

**Prices (Polestars):** Sedecad 5,000, Thirteenth Wheel 36,000, Jet 130,000, Gold 850,000.

**Length (sixteen seeds each):** 4×20 day 25.5 (20.6 to 33.3, one game under day 21); 2×10 day 27.8 (23.1 to 35.1); 1×15 day 35.2 (31 to 39).

## Stage 9: the Harmonist tunes for the Halls together (shipped)

**What was wrong.** Twenty-four seeds: leaving the Deep Trains stars unbought cost 0.3 days, but switching off only their mass bonus cost 7.2, so deeper trains were slowing the game. Capping Train Depth at 4 ended it 2.4 days sooner. The loss was in the last two Ages, where the brightest chord is a Syzygy: the Harmonist tuned each Hall alone, and with deep trains it chose long, intricate periods that form few simple ratios with the other Halls'.

**The Harmonist now:**
- with the brightest-chord goal, also counts the resonances a Hall's periods would sound against the periods mounted in the other Halls (`harmonist_cross`; 2×10 ends day 17.7 with it, 26.8 without);
- past Train Depth 4, also searches only the periods a train of four builds and keeps the better tuning (`harmonist_shallow`; day 16.0 with it, 17.7 without). Depth past 4 now costs about 0.6 days, and Deep Trains are worth +1.7.

Limiting the Halls' combined cycle instead made the game slower (an hour: +3.8 days; fifteen minutes: +9.3) and was dropped.

**Prices (Polestars):** Eleventh Wheel 1,300, Thirteenth Wheel 100,000, Jet 2,000,000, Gold 12,000,000.

**Length (sixteen seeds each):** 4×20 day 24.3 (21.1 to 30.5); 2×10 day 27.0 (23.1 to 31.1); 1×15 day 37.2 (33 to 46).
