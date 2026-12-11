//! Values derived from the state: tempo, limit, masses, strengths, costs (`src/engine/derived.ts`).

use crate::content::economy::econ;
use crate::content::halls::HALLS;
use crate::content::spheres::SPHERES;
use crate::content::vigils::{MAX_RANK, VIGILS, vigil_by_id};
use crate::decimal::{Decimal, js_number_to_string};
use crate::jsmath::{self, log10, pow};
use crate::resonance::{level_from_insight, res_by_key};
use crate::state::GameState;

/// Something bought with Lumen (`BuyItem`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BuyItem {
    Mainspring,
    Escapement,
    Depth,
    Prime3,
    Sphere { hall: usize, sphere: usize },
    Mass { hall: usize, sphere: usize },
}

impl BuyItem {
    /// The `kind` tag of the TypeScript item.
    pub fn kind(&self) -> &'static str {
        match self {
            BuyItem::Mainspring => "mainspring",
            BuyItem::Escapement => "escapement",
            BuyItem::Depth => "depth",
            BuyItem::Prime3 => "prime3",
            BuyItem::Sphere { .. } => "sphere",
            BuyItem::Mass { .. } => "mass",
        }
    }
}

fn log2() -> f64 {
    log10(2.0)
}

fn log3() -> f64 {
    log10(3.0)
}

pub fn has(s: &GameState, id: &str) -> bool {
    s.nodes.truthy(id)
}

pub fn has_axiom(s: &GameState, id: &str) -> bool {
    s.axioms.truthy(id)
}

pub fn period(gears: &[f64]) -> f64 {
    let mut p = 1.0;
    for &g in gears {
        p *= g;
    }
    p
}

pub fn tempo(s: &GameState) -> f64 {
    if !s.works.mainspring {
        return 0.0;
    }
    let mut t = pow(econ().escapement.mult, s.works.escapement);
    for id in ["e.spring1", "e.spring2", "e.spring3"] {
        if has(s, id) {
            t *= 2.0;
        }
    }
    if s.vigils_done.truthy("still") {
        t *= econ().vigil_rewards.still;
    }
    t
}

pub fn limit(s: &GameState) -> f64 {
    if has_axiom(s, "lim16") {
        16.0
    } else if has_axiom(s, "lim12") {
        12.0
    } else if has(s, "l.decad") {
        10.0
    } else if has(s, "l.octonary") {
        8.0
    } else if has(s, "l.senarius") {
        6.0
    } else {
        4.0
    }
}

pub fn primes_unlocked(s: &GameState) -> Vec<f64> {
    let mut p = vec![2.0];
    if s.works.prime3 || has(s, "g.third") {
        p.push(3.0);
    }
    if has(s, "g.fifth") {
        p.push(5.0);
    }
    if has(s, "g.seventh") {
        p.push(7.0);
    }
    if has_axiom(s, "p11") {
        p.push(11.0);
    }
    if has_axiom(s, "p13") {
        p.push(13.0);
    }
    p
}

/// Gears usable in a Hall (the Hall of Glass forbids the 2-gear).
pub fn primes_for(s: &GameState, hall: usize) -> Vec<f64> {
    let p = primes_unlocked(s);
    if HALLS[hall].no_two {
        p.into_iter().filter(|&x| x != 2.0).collect()
    } else {
        p
    }
}

pub fn depth_cap(s: &GameState) -> f64 {
    let mut d = 4.0;
    for id in ["g.deep1", "g.deep2", "g.deep3"] {
        if has(s, id) {
            d += 1.0;
        }
    }
    d
}

/// All periods buildable from these primes with at most `depth` gears, ascending.
pub fn periods_from(primes: &[f64], depth: f64) -> Vec<f64> {
    let mut set = vec![1.0];
    let mut d = 0.0;
    while d < depth {
        let mut next = set.clone();
        for &v in &set {
            for &p in primes {
                next.push(v * p);
            }
        }
        next.sort_by(f64::total_cmp);
        next.dedup();
        set = next;
        d += 1.0;
    }
    set
}

pub fn periods_list(s: &GameState, hall: usize) -> Vec<f64> {
    periods_from(&primes_for(s, hall), s.works.depth)
}

/// One resonance a period would form: with sphere `with`, as ratio `key`; `new` when not yet discovered.
#[derive(Clone, Debug, PartialEq)]
pub struct Ring {
    pub with: usize,
    pub key: String,
    pub new: bool,
}

/// What sphere `sphere` on period `p` would ring with every other sphere mounted in the draft of
/// `hall`, in sphere order. A pair rings when its reduced ratio is within the current Limit.
pub fn period_rings(s: &GameState, hall: usize, sphere: usize, p: f64) -> Vec<Ring> {
    let lim = limit(s);
    s.halls[hall]
        .spheres
        .iter()
        .enumerate()
        .filter(|&(j, o)| j != sphere && o.owned && o.draft_mounted)
        .filter_map(|(j, o)| {
            let r = crate::resonance::ratio_key(p, period(&o.draft_gears))?;
            (r.a <= lim).then(|| Ring {
                with: j,
                new: !s.codex.get(&r.key).is_some_and(|c| c.discovered),
                key: r.key,
            })
        })
        .collect()
}

pub fn periods_available(s: &GameState, hall: usize) -> usize {
    periods_list(s, hall).len()
}

pub fn mass_every(s: &GameState) -> f64 {
    if has(s, "f.assay") {
        econ().mass.assay_every
    } else {
        econ().mass.milestone_every
    }
}

pub fn log_mass(s: &GameState, hall: usize, i: usize) -> f64 {
    let sp = &s.halls[hall].spheres[i];
    let lv = sp.mass_level;
    let mut l = log10(SPHERES[i].mass) + log10(1.0 + lv) + (lv / mass_every(s)).floor() * log2();
    for id in ["f.heavy1", "f.heavy2"] {
        if has(s, id) {
            l += log3();
        }
    }
    if has(s, "f.heavy3") {
        l += log10(econ().heavy3_mass);
    }
    for id in ["g.deep1", "g.deep2", "g.deep3"] {
        if has(s, id) {
            l += log10(econ().deep_mass);
        }
    }
    if s.vigils_done.truthy("three") {
        l += log10(econ().vigil_rewards.three);
    }
    if HALLS[hall].mass_mult.is_some() {
        l += log10(econ().gold_mass_mult);
    }
    l
}

pub fn mass_of(s: &GameState, hall: usize, i: usize) -> f64 {
    pow(10.0, log_mass(s, hall, i))
}

const OCTAVES: [&str; 4] = ["2:1", "4:1", "8:1", "16:1"];
const PRIMES: [f64; 6] = [2.0, 3.0, 5.0, 7.0, 11.0, 13.0];

pub fn insight_of(s: &GameState, key: &str) -> f64 {
    s.codex.get(key).map_or(0.0, |r| r.insight)
}

pub fn level_of(s: &GameState, key: &str) -> f64 {
    level_from_insight(insight_of(s, key))
}

/// Resonance strength (spec 5.4) for a Hall; `None` (the TypeScript hall = -1) for a Syzygy chord.
pub fn strength(s: &GameState, key: &str, hall: Option<usize>) -> f64 {
    let Some(def) = res_by_key(key) else {
        return 0.0;
    };
    let mut st = def.tier * level_of(s, key);
    if s.vigils_done.truthy("silence") && OCTAVES.contains(&key) {
        st *= econ().vigil_rewards.silence;
    }
    if s.vigils_done.truthy("strangers") && PRIMES.contains(&def.a) && PRIMES.contains(&def.b) {
        st *= econ().vigil_rewards.strangers;
    }
    if let Some(h) = hall
        && let Some(b) = HALLS[h].strength_bonus
    {
        st *= 1.0 + b;
    }
    st
}

/// log10 of what the Zenith multiplies every chord by. It is dark during a Vigil.
pub fn zenith_log(s: &GameState) -> f64 {
    if s.vigil.is_some() {
        0.0
    } else {
        s.zenith * econ().zenith.log_gain
    }
}

pub fn log_global(s: &GameState) -> f64 {
    let e = econ();
    let comet = if s.flags.truthy("cometNight") {
        log10(comet_mult(s))
    } else {
        0.0
    };
    zenith_log(s)
        + comet
        + log10(
            (1.0 + e.star_log_bonus * log10(1.0 + s.starlight_total))
                * (1.0 + e.polestar_bonus * s.polestars_total),
        )
}

/// What a Hall's Grand Conjunction is multiplied by (the Hall of Jet's rule).
pub fn gc_mult(hall: usize) -> Option<f64> {
    HALLS[hall].jet_only.then(|| econ().jet_gc_mult)
}

pub fn log_g(s: &GameState, hall: usize) -> f64 {
    log_global(s) + gc_mult(hall).map_or(0.0, log10)
}

pub fn insight_mult(s: &GameState) -> f64 {
    let mut m = 1.0;
    for id in ["l.attune1", "l.attune2", "l.attune3"] {
        if has(s, id) {
            m *= 2.0;
        }
    }
    if s.vigils_done.truthy("fog") {
        m *= econ().vigil_rewards.fog;
    }
    m
}

/// Ranks a Vigil can be kept to under the economy in force.
pub fn vigil_max_rank() -> f64 {
    jsmath::max(
        1.0,
        jsmath::min(econ().vigil_max_rank, MAX_RANK as f64).floor(),
    )
}

/// The rank a Vigil has been kept to (0 = never).
pub fn vigil_rank(s: &GameState, id: &str) -> f64 {
    let kept = if s.vigils_done.truthy(id) { 1.0 } else { 0.0 };
    jsmath::min(
        vigil_max_rank(),
        jsmath::max(kept, s.vigil_ranks.get(id).copied().unwrap_or(0.0)),
    )
}

/// log10 of the chord the Vigil's next rank needs; None once every rank is kept.
pub fn vigil_next_goal(s: &GameState, id: &str) -> Option<f64> {
    let rank = vigil_rank(s, id);
    if rank >= vigil_max_rank() {
        return None;
    }
    vigil_by_id(id).map(|v| v.goals[rank as usize])
}

/// What the Vigil ranks kept after the first multiply an Age's Polestars by.
pub fn rank_bonus(s: &GameState) -> f64 {
    let extra: f64 = VIGILS
        .iter()
        .map(|v| jsmath::max(0.0, vigil_rank(s, v.id) - 1.0))
        .sum();
    1.0 + econ().vigil_rank_bonus * extra
}

pub fn offline_cap_sec(s: &GameState) -> f64 {
    if has_axiom(s, "perpetual") {
        7.0 * 86400.0
    } else if has(s, "e.long3") {
        48.0 * 3600.0
    } else if has(s, "e.long2") {
        24.0 * 3600.0
    } else if has(s, "e.long1") {
        16.0 * 3600.0
    } else {
        econ().offline_base_hours * 3600.0
    }
}

pub fn comets_on(s: &GameState) -> bool {
    has(s, "e.comet") || s.vigil.as_deref() == Some("comet")
}

pub fn comet_mult(s: &GameState) -> f64 {
    (if has(s, "e.bright") {
        econ().comet.bright_mult
    } else {
        econ().comet.mult
    }) * (if has(s, "e.tails") {
        econ().comet.tails_mult
    } else {
        1.0
    }) * (if s.vigils_done.truthy("comet") {
        econ().vigil_rewards.comet
    } else {
        1.0
    })
}

pub fn comet_window_sec(s: &GameState) -> f64 {
    econ().comet.window_sec * if has(s, "e.tails") { 2.0 } else { 1.0 }
}

pub fn mounts_allowed(s: &GameState, hall: usize) -> usize {
    if s.vigil.as_deref() == Some("three") {
        HALLS[hall].mounts.min(3)
    } else {
        HALLS[hall].mounts
    }
}

pub fn sphere_unlocked(s: &GameState, i: usize) -> bool {
    SPHERES[i].node.is_none_or(|n| has(s, n))
}

pub fn sphere_cost(hall: usize, i: usize) -> f64 {
    SPHERES[i].cost * pow(10.0, econ().hall_cost_exp * hall as f64)
}

pub fn mass_growth(s: &GameState) -> f64 {
    if s.vigils_done.truthy("lead") {
        econ().mass.lead_vigil_growth
    } else {
        econ().mass.growth
    }
}

pub fn mass_base_cost(hall: usize, i: usize) -> f64 {
    jsmath::max(
        econ().mass.min_base,
        econ().mass.frac * sphere_cost(hall, i),
    )
}

/// `ECON.depthCosts[i] ?? Infinity`.
fn depth_cost(i: f64) -> f64 {
    let costs = &econ().depth_costs;
    if i >= 0.0 && i.fract() == 0.0 && (i as usize) < costs.len() {
        costs[i as usize]
    } else {
        f64::INFINITY
    }
}

pub fn cost_of(s: &GameState, item: &BuyItem) -> Decimal {
    let e = econ();
    match *item {
        BuyItem::Mainspring => Decimal::from(e.mainspring_cost),
        BuyItem::Escapement => {
            Decimal::pow(e.escapement.growth, s.works.escapement) * e.escapement.base
        }
        BuyItem::Depth => Decimal::from(depth_cost(s.works.depth + 1.0)),
        BuyItem::Prime3 => Decimal::from(e.prime3_cost),
        BuyItem::Sphere { hall, sphere } => Decimal::from(sphere_cost(hall, sphere)),
        BuyItem::Mass { hall, sphere } => {
            let sp = &s.halls[hall].spheres[sphere];
            Decimal::pow(mass_growth(s), sp.mass_level) * mass_base_cost(hall, sphere)
        }
    }
}

pub fn owned_count(s: &GameState, hall: usize) -> usize {
    s.halls[hall].spheres.iter().filter(|x| x.owned).count()
}

/// Why an item cannot be bought right now, ignoring cost; None if it can.
pub fn blocker(s: &GameState, item: &BuyItem) -> Option<String> {
    match *item {
        BuyItem::Mainspring => s.works.mainspring.then(|| "Wound".into()),
        BuyItem::Escapement => {
            if !s.works.mainspring {
                return Some("Needs the Mainspring".into());
            }
            (s.works.escapement >= econ().escapement.max_level)
                .then(|| "The escapement can go no faster".into())
        }
        BuyItem::Depth => (s.works.depth >= depth_cap(s)).then(|| {
            format!(
                "Train Depth is at its cap ({})",
                js_number_to_string(depth_cap(s))
            )
        }),
        BuyItem::Prime3 => primes_unlocked(s)
            .contains(&3.0)
            .then(|| "Already cut".into()),
        BuyItem::Sphere { hall, sphere } => {
            let hs = &s.halls[hall];
            let sp = &hs.spheres[sphere];
            if !hs.owned {
                return Some("Hall not built".into());
            }
            if sp.owned {
                return Some("Owned".into());
            }
            if !sphere_unlocked(s, sphere) {
                return Some("Not yet discovered".into());
            }
            if sphere > 0 && !hs.spheres[sphere - 1].owned {
                return Some(format!("Needs {} first", SPHERES[sphere - 1].name));
            }
            if owned_count(s, hall) >= periods_available(s, hall) {
                return Some(format!(
                    "Needs Train Depth {}",
                    js_number_to_string(s.works.depth + 1.0)
                ));
            }
            None
        }
        BuyItem::Mass { hall, sphere } => {
            let sp = &s.halls[hall].spheres[sphere];
            if !sp.owned {
                return Some("Not owned".into());
            }
            if s.vigil.as_deref() == Some("lead") {
                return Some("Lead: no mass upgrades".into());
            }
            None
        }
    }
}
