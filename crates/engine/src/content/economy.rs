//! Every balance constant that is not part of a content table (`ECON`).
//!
//! The values are fixed for the game. The balance bot may replace them once, before anything reads
//! them, with [`set_econ`] (the TypeScript bot patches `ECON` from the `ECON` environment variable).

use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EscapementEcon {
    pub base: f64,
    pub growth: f64,
    pub mult: f64,
    pub max_level: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MassEcon {
    pub min_base: f64,
    pub frac: f64,
    pub growth: f64,
    pub lead_vigil_growth: f64,
    pub milestone_every: f64,
    pub assay_every: f64,
}

/// Starlight = floor(mult * 10^(k * (log10 BC - offset)) * share), where share is the Night's
/// length in units of `full_night_sec`: a Night pays in proportion to how long it lasted, at the
/// rate of its brightest chord. Below one unit the share is raised to `share_power`, so Dawn every
/// few minutes does not pay.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StarlightEcon {
    pub offset: f64,
    pub k: f64,
    pub mult: f64,
    pub full_night_sec: f64,
    pub share_power: f64,
}

/// Polestars = floor(rate * Age seconds / full_age_sec): an Age pays in proportion to how long it
/// lasted, at the rate of its brightest chord. The rate is `exp_rate` a day at a chord of
/// 10^`exp_at` and ten times that for every `exp_div` orders of magnitude brighter, so that one
/// order is worth the same share at every stage of the game; nothing below 10^`offset`.
/// With `exp_div` 0 it is the rule before: ((log10 BC - offset) / div)^power.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PolestarEcon {
    pub offset: f64,
    pub div: f64,
    pub power: f64,
    pub exp_at: f64,
    pub exp_rate: f64,
    pub exp_div: f64,
    /// 0 pays every Age the full rate whatever its length (the rule before Ages were timed).
    pub full_age_sec: f64,
}

/// Polestar price of each Axiom.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AxiomCosts {
    pub p11: f64,
    pub p13: f64,
    pub lim12: f64,
    pub lim16: f64,
    pub memory: f64,
    pub sympathy: f64,
    pub perpetual: f64,
    pub cartography: f64,
}

/// What the rewards of seven Vigils are worth (Lead sets a growth, which is with mass).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VigilRewards {
    /// Silence: strength of the octave-family resonances times this.
    pub silence: f64,
    /// Three: all mass times this.
    pub three: f64,
    /// The Still Hand: Tempo times this.
    pub still: f64,
    /// The Long Count: added to the log10 brightness used for Starlight, and what the Zenith's
    /// price is divided by.
    pub long: f64,
    pub long_zenith: f64,
    /// Fog: Insight times this.
    pub fog: f64,
    /// Strangers: strength of resonances between two primes times this.
    pub strangers: f64,
    /// The Comet: comet multiplier times this.
    pub comet: f64,
}

/// The Zenith: the one star that can be raised again and again. Level n costs
/// base * growth^n Starlight, and each level adds `log_gain` to the log10 of every chord.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZenithEcon {
    pub base: f64,
    pub growth: f64,
    /// The growth once Stellar Cartography is held.
    pub cartography_growth: f64,
    pub log_gain: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CometEcon {
    pub min_sec: f64,
    pub max_sec: f64,
    pub window_sec: f64,
    pub mult: f64,
    /// Longer Tails: comet multiplier times this.
    pub tails_mult: f64,
    /// Brighter Comets' multiplier.
    pub bright_mult: f64,
    /// With the Comet-catcher, a comet caught multiplies every chord for the rest of the Night.
    pub lingers: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Econ {
    pub mainspring_cost: f64,
    pub escapement: EscapementEcon,
    pub mass: MassEcon,
    /// Lumen cost to reach each Train Depth (index = depth).
    pub depth_costs: Vec<f64>,
    pub prime3_cost: f64,
    /// Hall h (0-based) multiplies sphere and depth costs by 10^(hallCostExp*h).
    pub hall_cost_exp: f64,
    pub starlight: StarlightEcon,
    /// First Dawn needs a Grand Conjunction of six or more spheres at least this bright (log10).
    pub first_dawn_log: f64,
    pub polestar: PolestarEcon,
    /// Polestar price of each Hall (index = Hall; Brass is free).
    pub hall_costs: Vec<f64>,
    pub axiom_costs: AxiomCosts,
    /// G = (1 + starLogBonus * log10(1 + Starlight earned ever)) * (1 + polestarBonus * Polestars earned ever)
    pub star_log_bonus: f64,
    pub polestar_bonus: f64,
    /// Ranks a Vigil can be kept to (1 = once, the rule before ranks), and what each rank after the
    /// first adds to the Polestars an Age earns.
    pub vigil_max_rank: f64,
    pub vigil_rank_bonus: f64,
    pub vigil_rewards: VigilRewards,
    /// Hall of Jet: what its Grand Conjunction is multiplied by.
    pub jet_gc_mult: f64,
    /// Hall of Gold: what its mass is multiplied by.
    pub gold_mass_mult: f64,
    /// Auto-Dawn: every Dawn pays this many times the Starlight.
    pub auto_dawn_starlight: f64,
    /// The Great Chord ends the game only at this log10 brightness or more.
    pub great_chord_log: f64,
    /// Each Deep Trains star multiplies all mass by this.
    pub deep_mass: f64,
    /// Sympathetic Strings: Insight multiplier for resonances sounding in a Syzygy.
    pub sympathy_insight: f64,
    /// Heavy Metals III multiplies all mass by this.
    pub heavy3_mass: f64,
    pub zenith: ZenithEcon,
    pub offline_base_hours: f64,
    pub comet: CometEcon,
    pub crank_lead_sec: f64,
    pub harmonist_budget: Vec<f64>,
    /// The Harmonist's brightest-chord goal counts resonances against the other Halls.
    pub harmonist_cross: bool,
    /// Past Train Depth 4 the Harmonist also searches the periods a train of four builds.
    pub harmonist_shallow: bool,
}

impl Default for Econ {
    fn default() -> Self {
        Econ {
            mainspring_cost: 15.0,
            escapement: EscapementEcon {
                base: 100.0,
                growth: 4.0,
                mult: 1.2,
                max_level: 24.0,
            },
            mass: MassEcon {
                min_base: 10.0,
                frac: 0.2,
                growth: 1.2,
                lead_vigil_growth: 1.18,
                milestone_every: 25.0,
                assay_every: 20.0,
            },
            depth_costs: vec![0.0, 0.0, 4e3, 1e6, 1e9, 1e12, 1e16, 1e21],
            prime3_cost: 1.5e4,
            hall_cost_exp: 6.0,
            starlight: StarlightEcon {
                offset: 7.0,
                k: 0.1,
                mult: 3.0,
                full_night_sec: 900.0,
                share_power: 2.0,
            },
            first_dawn_log: 8.5,
            polestar: PolestarEcon {
                offset: 24.0,
                div: 4.0,
                power: 1.5,
                exp_at: 40.0,
                exp_rate: 8.0,
                exp_div: 30.0,
                full_age_sec: 86400.0,
            },
            // Priced against the Polestars a day each stage earns with the Vigil ranks within
            // reach kept and the Zenith raised, so that the whole ladder takes about a month (the balance bot's `CADENCE`
            // runs measure it).
            hall_costs: vec![0.0, 5.0, 2_000_000.0, 30_000_000.0],
            axiom_costs: AxiomCosts {
                p11: 1300.0,
                p13: 100_000.0,
                lim12: 170.0,
                lim16: 5000.0,
                memory: 20.0,
                sympathy: 150.0,
                perpetual: 20.0,
                cartography: 300.0,
            },
            star_log_bonus: 1.0,
            polestar_bonus: 0.5,
            vigil_max_rank: 5.0,
            vigil_rank_bonus: 0.04,
            vigil_rewards: VigilRewards {
                silence: 2.0,
                three: 5.0,
                still: 2.0,
                long: 1.0,
                long_zenith: 4.0,
                fog: 2.0,
                strangers: 1.5,
                comet: 5.0,
            },
            jet_gc_mult: 1e10,
            gold_mass_mult: 1e20,
            auto_dawn_starlight: 10.0,
            great_chord_log: 205.0,
            deep_mass: 10.0,
            sympathy_insight: 1000.0,
            heavy3_mass: 100.0,
            // Each level: every chord x1.5, for four times the Starlight of the level before.
            zenith: ZenithEcon {
                base: 2000.0,
                growth: 4.0,
                cartography_growth: 2.0,
                log_gain: 0.176_091_259_055_681_24,
            },
            offline_base_hours: 8.0,
            comet: CometEcon {
                min_sec: 600.0,
                max_sec: 1200.0,
                window_sec: 3.0,
                mult: 5.0,
                tails_mult: 10.0,
                bright_mult: 100.0,
                lingers: true,
            },
            crank_lead_sec: 2.0,
            harmonist_budget: vec![0.0, 200.0, 5000.0, 40000.0],
            harmonist_cross: true,
            harmonist_shallow: true,
        }
    }
}

static ECON: OnceLock<Econ> = OnceLock::new();

/// The economy in force (`ECON`).
pub fn econ() -> &'static Econ {
    ECON.get_or_init(Econ::default)
}

/// Replace the economy for this process (balance experiments only). Fails, returning `e`, once
/// anything has read it.
pub fn set_econ(e: Econ) -> Result<(), Box<Econ>> {
    ECON.set(e).map_err(Box::new)
}
