//! Brass Heavens engine: a deterministic simulation of the orrery. No I/O, no clock, no unseeded
//! randomness — the game, the replay viewer and the balance bot all run the same code.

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
pub mod math;
pub mod milestones;
pub mod prestige;
pub mod resonance;
pub mod save;
pub mod state;
pub mod tuning;
