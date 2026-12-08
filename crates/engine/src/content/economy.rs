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

/// Starlight = floor(mult * 10^(k * (log10 BC - offset)) * min(1, Night seconds / full_night_sec)^share_power):
/// a Night shorter than `full_night_sec` pays a share that grows faster than its length, so each
/// minute of a short Night is worth more than the one before and Dawn every few minutes does not pay.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StarlightEcon {
    pub offset: f64,
    pub k: f64,
    pub mult: f64,
    pub full_night_sec: f64,
    pub share_power: f64,
}

/// Polestars = floor(((log10 BC of the Age - offset) / div)^power).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PolestarEcon {
    pub offset: f64,
    pub div: f64,
    pub power: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CometEcon {
    pub min_sec: f64,
    pub max_sec: f64,
    pub window_sec: f64,
    pub mult: f64,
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
    /// G = (1 + starLogBonus * log10(1 + Starlight earned ever)) * (1 + polestarBonus * Polestars earned ever)
    pub star_log_bonus: f64,
    pub polestar_bonus: f64,
    pub offline_base_hours: f64,
    pub comet: CometEcon,
    pub crank_lead_sec: f64,
    pub harmonist_budget: Vec<f64>,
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
            },
            star_log_bonus: 1.0,
            polestar_bonus: 0.5,
            offline_base_hours: 8.0,
            comet: CometEcon {
                min_sec: 600.0,
                max_sec: 1200.0,
                window_sec: 3.0,
                mult: 5.0,
            },
            crank_lead_sec: 2.0,
            harmonist_budget: vec![0.0, 200.0, 5000.0, 40000.0],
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
