//! Brass Heavens engine: a deterministic simulation of the orrery. No I/O, no clock, no unseeded
//! randomness — the game, the replay viewer and the balance bot all run the same code.
//!
//! # TypeScript → Rust
//!
//! Every export of `src/engine/**` (one Rust module per TypeScript file, `content/` as a submodule,
//! names in snake_case; types and constants keep their names), then the Rust-only helpers and the
//! JavaScript built-ins the port reimplements.
//!
//! | TypeScript file | export | Rust |
//! |---|---|---|
//! | `actions.ts` | `canAfford` | [`actions::can_afford`] |
//! | `actions.ts` | `gearsFor` | [`actions::gears_for`] |
//! | `actions.ts` | `freePeriod` | [`actions::free_period`] |
//! | `actions.ts` | `buy` | [`actions::buy`] |
//! | `actions.ts` | `buyMax` | [`actions::buy_max`] |
//! | `actions.ts` | `setGear` | [`actions::set_gear`] |
//! | `actions.ts` | `setDraftPeriod` | [`actions::set_draft_period`] |
//! | `actions.ts` | `toggleMount` | [`actions::toggle_mount`] |
//! | `actions.ts` | `validateDraft` | [`actions::validate_draft`] |
//! | `actions.ts` | `vigilBroken` | [`actions::vigil_broken`] |
//! | `actions.ts` | `draftChanged` | [`actions::draft_changed`] |
//! | `actions.ts` | `engage` | [`actions::engage`] |
//! | `actions.ts` | `resetDraft` | [`actions::reset_draft`] |
//! | `actions.ts` | `queueEngage` | [`actions::queue_engage`] |
//! | `advance.ts` | `AdvanceReport` | [`advance::AdvanceReport`] |
//! | `advance.ts` | `newReport` | [`advance::new_report`] |
//! | `advance.ts` | `decFromLog` | [`advance::dec_from_log`] |
//! | `advance.ts` | `advanceBeats` | [`advance::advance_beats`] |
//! | `advance.ts` | `crank` | [`advance::crank`] |
//! | `advance.ts` | `AdvanceOpts` | [`advance::AdvanceOpts`] |
//! | `advance.ts` | `advanceTime` | [`advance::advance_time`] (+ [`advance::advance_time_with_report`]) |
//! | `advance.ts` | `catchUp` | [`advance::catch_up`] |
//! | `automation.ts` | `autoBuy` | [`automation::auto_buy`] |
//! | `automation.ts` | `cometCatch` | [`automation::comet_catch`] |
//! | `automation.ts` | `autoEngageAllowed` | [`automation::auto_engage_allowed`] |
//! | `automation.ts` | `autoHarmonistAllowed` | [`automation::auto_harmonist_allowed`] |
//! | `automation.ts` | `autoDawnAllowed` | [`automation::auto_dawn_allowed`] |
//! | `automation.ts` | `{ HALLS } (re-export)` | [`content::halls::HALLS`] |
//! | `cache.ts` | `invalidate` | [`cache::invalidate`] |
//! | `cache.ts` | `versionOf` | [`cache::version_of`] |
//! | `comets.ts` | `cometInterval` | [`comets::comet_interval`] |
//! | `comets.ts` | `normalizeComets` | [`comets::normalize_comets`] |
//! | `comets.ts` | `upcomingComets` | [`comets::upcoming_comets`] → [`comets::CometWindow`] |
//! | `commands.ts` | `MAX_CRANK_BATCH` | [`commands::MAX_CRANK_BATCH`] |
//! | `commands.ts` | `Command` | [`commands::Command`] (+ [`commands::AutoSet`] for `{c: 'auto'}`) |
//! | `commands.ts` | `parseCommand` | [`commands::parse_command`] |
//! | `commands.ts` | `buyAllMass` | [`commands::buy_all_mass`] |
//! | `commands.ts` | `applyCommand` | [`commands::apply_command`] |
//! | `content/axioms.ts` | `AxiomDef` | [`content::axioms::AxiomDef`] |
//! | `content/axioms.ts` | `AXIOMS` | [`content::axioms::AXIOMS`] |
//! | `content/economy.ts` | `ECON` | [`content::economy::econ`] (read), [`content::economy::Econ`], [`content::economy::set_econ`] |
//! | `content/firmament.ts` | `Constellation` | [`content::firmament::Constellation`] |
//! | `content/firmament.ts` | `NodeDef` | [`content::firmament::NodeDef`] |
//! | `content/firmament.ts` | `CONSTELLATIONS` | [`content::firmament::CONSTELLATIONS`] |
//! | `content/firmament.ts` | `NODES` | [`content::firmament::NODES`] |
//! | `content/firmament.ts` | `NODE_BY_ID` | [`content::firmament::node_by_id`] |
//! | `content/firmament.ts` | `POLE_MIN_NODES` | [`content::firmament::POLE_MIN_NODES`] |
//! | `content/halls.ts` | `HallDef` | [`content::halls::HallDef`] |
//! | `content/halls.ts` | `HALLS` | [`content::halls::HALLS`] |
//! | `content/journal.ts` | `Page` | [`content::journal::Page`] |
//! | `content/journal.ts` | `JOURNAL` | [`content::journal::JOURNAL`] |
//! | `content/journal.ts` | `PAGE_BY_ID` | [`content::journal::page_by_id`] |
//! | `content/names.ts` | `RES_NAMES` | [`content::names::RES_NAMES`] (+ [`content::names::res_name`]) |
//! | `content/spheres.ts` | `SphereDef` | [`content::spheres::SphereDef`] |
//! | `content/spheres.ts` | `SPHERES` | [`content::spheres::SPHERES`] |
//! | `content/vigils.ts` | `VigilDef` | [`content::vigils::VigilDef`] |
//! | `content/vigils.ts` | `VIGILS` | [`content::vigils::VIGILS`] |
//! | `content/vigils.ts` | `VIGIL_BY_ID` | [`content::vigils::vigil_by_id`] |
//! | `derived.ts` | `BuyItem` | [`derived::BuyItem`] |
//! | `derived.ts` | `has` | [`derived::has`] |
//! | `derived.ts` | `hasAxiom` | [`derived::has_axiom`] |
//! | `derived.ts` | `period` | [`derived::period`] |
//! | `derived.ts` | `tempo` | [`derived::tempo`] |
//! | `derived.ts` | `limit` | [`derived::limit`] |
//! | `derived.ts` | `primesUnlocked` | [`derived::primes_unlocked`] |
//! | `derived.ts` | `primesFor` | [`derived::primes_for`] |
//! | `derived.ts` | `depthCap` | [`derived::depth_cap`] |
//! | `derived.ts` | `periodsFrom` | [`derived::periods_from`] |
//! | `derived.ts` | `periodsList` | [`derived::periods_list`] |
//! | `derived.ts` | `periodsAvailable` | [`derived::periods_available`] |
//! | `derived.ts` | `massEvery` | [`derived::mass_every`] |
//! | `derived.ts` | `logMass` | [`derived::log_mass`] |
//! | `derived.ts` | `massOf` | [`derived::mass_of`] |
//! | `derived.ts` | `insightOf` | [`derived::insight_of`] |
//! | `derived.ts` | `levelOf` | [`derived::level_of`] |
//! | `derived.ts` | `strength` | [`derived::strength`] |
//! | `derived.ts` | `logGlobal` | [`derived::log_global`] |
//! | `derived.ts` | `logG` | [`derived::log_g`] |
//! | `derived.ts` | `insightMult` | [`derived::insight_mult`] |
//! | `derived.ts` | `offlineCapSec` | [`derived::offline_cap_sec`] |
//! | `derived.ts` | `cometsOn` | [`derived::comets_on`] |
//! | `derived.ts` | `cometMult` | [`derived::comet_mult`] |
//! | `derived.ts` | `cometWindowSec` | [`derived::comet_window_sec`] |
//! | `derived.ts` | `mountsAllowed` | [`derived::mounts_allowed`] |
//! | `derived.ts` | `sphereUnlocked` | [`derived::sphere_unlocked`] |
//! | `derived.ts` | `sphereCost` | [`derived::sphere_cost`] |
//! | `derived.ts` | `massGrowth` | [`derived::mass_growth`] |
//! | `derived.ts` | `massBaseCost` | [`derived::mass_base_cost`] |
//! | `derived.ts` | `costOf` | [`derived::cost_of`] |
//! | `derived.ts` | `ownedCount` | [`derived::owned_count`] |
//! | `derived.ts` | `blocker` | [`derived::blocker`] |
//! | `harmonist.ts` | `Goal` | [`harmonist::Goal`] |
//! | `harmonist.ts` | `SearchInput` | [`harmonist::SearchInput`] |
//! | `harmonist.ts` | `EvalResult` | [`harmonist::EvalResult`] |
//! | `harmonist.ts` | `evalTuning` | [`harmonist::eval_tuning`] |
//! | `harmonist.ts` | `SearchResult` | [`harmonist::SearchResult`] |
//! | `harmonist.ts` | `searchTuning` | [`harmonist::search_tuning`] |
//! | `harmonist.ts` | `buildSearchInput` | [`harmonist::build_search_input`] |
//! | `harmonist.ts` | `applyPeriods` | [`harmonist::apply_periods`] |
//! | `harmonist.ts` | `harmonize` | [`harmonist::harmonize`] |
//! | `harmonist.ts` | `suggestOneChange` | [`harmonist::suggest_one_change`] → [`harmonist::Suggestion`] |
//! | `harmonist.ts` | `tuningSignature` | [`harmonist::tuning_signature`] |
//! | `journalHooks.ts` | `checkJournal` | [`journal_hooks::check_journal`] |
//! | `live.ts` | `HallLive` | [`live::HallLive`] |
//! | `live.ts` | `SyzData` | [`live::SyzData`] |
//! | `live.ts` | `Live` | [`live::Live`] |
//! | `live.ts` | `compileHall` | [`live::compile_hall`] |
//! | `live.ts` | `buildSyzygy` | [`live::build_syzygy`] |
//! | `live.ts` | `live` | [`live::live`] |
//! | `live.ts` | `exactSyzygyCounts` | [`live::exact_syzygy_counts`] |
//! | `math.ts` | `MAX_SAFE` | [`math::MAX_SAFE`] |
//! | `math.ts` | `gcd` | [`math::gcd`] |
//! | `math.ts` | `lcmSafe` | [`math::lcm_safe`] |
//! | `math.ts` | `lcmAll` | [`math::lcm_all`] |
//! | `math.ts` | `largestPrimeFactor` | [`math::largest_prime_factor`] |
//! | `math.ts` | `popcount` | [`math::popcount`] |
//! | `math.ts` | `multiplesIn` | [`math::multiples_in`] |
//! | `math.ts` | `logAdd` | [`math::log_add`] |
//! | `math.ts` | `mulberry32` | [`math::mulberry32`] → [`math::Mulberry32`] |
//! | `milestones.ts` | `pushEvent` | [`milestones::push_event`] |
//! | `milestones.ts` | `onSegment` | none: the hook list is fixed — [`milestones::after_segment`] always calls [`journal_hooks::check_journal`] (what importing `journalHooks.ts` registers) |
//! | `milestones.ts` | `afterSegment` | [`milestones::after_segment`] |
//! | `prestige.ts` | `setNightTuner` | none: [`prestige::reset_night`] always calls [`harmonist::night_tuner`] (what importing `harmonist.ts` registers) |
//! | `prestige.ts` | `dawnGain` | [`prestige::dawn_gain`] |
//! | `prestige.ts` | `canDawn` | [`prestige::can_dawn`] |
//! | `prestige.ts` | `resetNight` | [`prestige::reset_night`] |
//! | `prestige.ts` | `dawn` | [`prestige::dawn`] |
//! | `prestige.ts` | `nodeCost` | [`prestige::node_cost`] |
//! | `prestige.ts` | `nodeBlocker` | [`prestige::node_blocker`] |
//! | `prestige.ts` | `buyNode` | [`prestige::buy_node`] |
//! | `prestige.ts` | `startVigil` | [`prestige::start_vigil`] |
//! | `prestige.ts` | `polestarGain` | [`prestige::polestar_gain`] |
//! | `prestige.ts` | `canPrecess` | [`prestige::can_precess`] |
//! | `prestige.ts` | `precess` | [`prestige::precess`] |
//! | `prestige.ts` | `buyHall` | [`prestige::buy_hall`] |
//! | `prestige.ts` | `buyAxiom` | [`prestige::buy_axiom`] |
//! | `prestige.ts` | `greatChordCoverage` | [`prestige::great_chord_coverage`] → [`prestige::Coverage`] |
//! | `resonance.ts` | `ResDef` | [`resonance::ResDef`] |
//! | `resonance.ts` | `Ratio` | [`resonance::Ratio`] |
//! | `resonance.ts` | `ratioKey` | [`resonance::ratio_key`] |
//! | `resonance.ts` | `ALL_RES` | [`resonance::all_res`] |
//! | `resonance.ts` | `RES_BY_KEY` | [`resonance::res_by_key`] |
//! | `resonance.ts` | `resonancesAtLimit` | [`resonance::resonances_at_limit`] |
//! | `resonance.ts` | `levelFromInsight` | [`resonance::level_from_insight`] |
//! | `resonance.ts` | `insightForLevel` | [`resonance::insight_for_level`] |
//! | `save.ts` | `serialize` | [`save::serialize`] |
//! | `save.ts` | `deserialize` | [`save::deserialize`] (errors: [`save::SaveError`]) |
//! | `save.ts` | `exportString` | [`save::export_string`] |
//! | `save.ts` | `importString` | [`save::import_string`] |
//! | `state.ts` | `SAVE_VERSION` | [`state::SAVE_VERSION`] |
//! | `state.ts` | `SphereSlot` | [`state::SphereSlot`] |
//! | `state.ts` | `HallState` | [`state::HallState`] |
//! | `state.ts` | `ResState` | [`state::ResState`] |
//! | `state.ts` | `Star` | [`state::Star`] |
//! | `state.ts` | `Notation` | [`state::Notation`] |
//! | `state.ts` | `Settings` | [`state::Settings`] |
//! | `state.ts` | `AutoSettings` | [`state::AutoSettings`] |
//! | `state.ts` | `Stats` | [`state::Stats`] |
//! | `state.ts` | `GameEvent` | [`state::GameEvent`] |
//! | `state.ts` | `GameState` | [`state::GameState`] |
//! | `state.ts` | `emptySphere` | [`state::empty_sphere`] |
//! | `state.ts` | `newHalls` | [`state::new_halls`] |
//! | `state.ts` | `newGame` | [`state::new_game`] |
//! | `tuning.ts` | `OrreryInput` | [`tuning::OrreryInput`] |
//! | `tuning.ts` | `ResonantPair` | [`tuning::ResonantPair`] |
//! | `tuning.ts` | `Compiled` | [`tuning::Compiled`] |
//! | `tuning.ts` | `compileOrrery` | [`tuning::compile_orrery`] |
//! | `tuning.ts` | `payoutOver` | [`tuning::payout_over`] |
//! | `tuning.ts` | `brightestIn` | [`tuning::brightest_in`] |
//! | `tuning.ts` | `avgPerBeat` | [`tuning::avg_per_beat`] |
//! | `tuning.ts` | `chordValue` | [`tuning::chord_value`] ([`tuning::ChordInput`] → [`tuning::ChordValue`]) |
//! | `state.ts` (Record<string, V> fields) | — | [`state::Record`] (insertion-ordered, as JS objects) |
//! | `state.ts` (`settings.reducedMotion`, `auto.harmonistGoal`, `works`) | — | [`state::ReducedMotion`], [`state::HarmonistGoal`], [`state::Works`] |
//! | `cache.ts` (the WeakMap entry) | — | [`cache::LiveCache`] (a field of [`state::GameState`]; `clone()` drops it) |
//! | `content/economy.ts` (nested objects of `ECON`) | — | [`content::economy::EscapementEcon`], [`content::economy::MassEcon`], [`content::economy::StarlightEcon`], [`content::economy::PolestarEcon`], [`content::economy::CometEcon`] |
//! | `content/firmament.ts` (`CONSTELLATIONS` entries) | — | [`content::firmament::ConstellationDef`] |
//! | `content/axioms.ts` (lookup by id) | — | [`content::axioms::axiom_by_id`] |
//! | `break_infinity.js` `Decimal` | — | [`decimal::Decimal`] (+ [`decimal::js_round`], [`decimal::js_pow`], [`decimal::js_number_to_string`], [`decimal::js_to_fixed`], [`decimal::js_to_exponential`], [`decimal::js_parse_float`]) |
//! | `Math.*`, `Number(string)`, `Math.imul`, `\|0`, `>>>0` | — | [`jsmath::log`], [`jsmath::log10`], [`jsmath::pow`], [`jsmath::max`], [`jsmath::min`], [`jsmath::max_of`], [`jsmath::min_of`], [`jsmath::string_to_number`], [`jsmath::imul`], [`jsmath::to_int32`], [`jsmath::to_uint32`] |
//! | `lz-string` `decompressFromBase64` (in `save.ts`) | — | [`lz::decompress_from_base64`] (with an output limit, [`save::MAX_SAVE_UNITS`]); compression uses the `lz-str` crate |
//! | `JSON.parse` / `JSON.stringify` (with the save reviver/replacer) | — | [`js::Json`], [`js::parse_json`], [`js::json_string`], [`js::json_string_tagged`], [`js::revive_numbers`] |
//! | `sim/bot.ts` | — | `src/bin/bot.rs` (`cargo run -p brass-engine --release --bin bot`) |

// Ported comparisons keep JavaScript's NaN behaviour (`!(x > 0)` is true for NaN), and index loops
// keep the TypeScript shape so the two can be read side by side.
#![allow(clippy::neg_cmp_op_on_partial_ord, clippy::needless_range_loop)]

pub mod actions;
pub mod advance;
pub mod automation;
pub mod cache;
pub mod comets;
pub mod commands;
pub mod content;
pub mod decimal;
pub mod derived;
pub mod harmonist;
pub mod journal_hooks;
pub mod js;
pub mod jsmath;
pub mod live;
pub mod lz;
pub mod math;
pub mod milestones;
pub mod prestige;
pub mod resonance;
pub mod save;
pub mod state;
pub mod tuning;
