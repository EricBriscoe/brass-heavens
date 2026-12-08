//! Dawn, the Firmament, Vigils, Precession, Halls and Axioms (`src/engine/prestige.ts`).

use crate::actions::gears_for;
use crate::cache::invalidate;
use crate::content::axioms::axiom_by_id;
use crate::content::economy::econ;
use crate::content::firmament::{Constellation, NODES, POLE_MIN_NODES, node_by_id};
use crate::content::halls::HALLS;
use crate::content::vigils::vigil_by_id;
use crate::decimal::Decimal;
use crate::derived::{
    has, has_axiom, mounts_allowed, period, periods_list, primes_for, rank_bonus,
};
use crate::harmonist::night_tuner;
use crate::jsmath::{self, imul, pow, to_int32};
use crate::math::{gcd, mulberry32};
use crate::resonance::{all_res, ratio_key};
use crate::state::{GameState, Record, Star, empty_sphere};

const MAX_STARS: f64 = 1500.0;

/// Starlight this Night earns for each `full_night_sec` it lasts, from its brightest chord.
pub fn dawn_rate(s: &GameState) -> f64 {
    if s.brightest == f64::NEG_INFINITY {
        return 0.0;
    }
    let st = &econ().starlight;
    let l = s.brightest
        + if s.vigils_done.truthy("long") {
            econ().vigil_rewards.long
        } else {
            0.0
        }
        - st.offset;
    if l >= 0.0 {
        let auto = if has(s, "a.dawn") {
            econ().auto_dawn_starlight
        } else {
            1.0
        };
        st.mult * pow(10.0, st.k * l) * auto
    } else {
        0.0
    }
}

pub fn dawn_gain(s: &GameState) -> f64 {
    (dawn_rate(s) * night_share(s)).floor()
}

/// How many times its Starlight rate a Night has earned so far: its length in units of
/// `full_night_sec`, less than that share while it is shorter than one unit.
pub fn night_share(s: &GameState) -> f64 {
    let st = &econ().starlight;
    if st.full_night_sec > 0.0 {
        let x = jsmath::max(0.0, s.night_time) / st.full_night_sec;
        if x < 1.0 { pow(x, st.share_power) } else { x }
    } else {
        1.0
    }
}

pub fn can_dawn(s: &GameState) -> bool {
    s.flags.truthy("dawnOpen")
}

fn mount_smallest(s: &mut GameState, hall: usize, count: usize) {
    // Under a Vigil, start from periods that keep its rule where any exist.
    let mut ps = periods_list(s, hall);
    let vigil = s.vigil.as_deref();
    let keep: Vec<f64> = ps
        .iter()
        .copied()
        .filter(|&p| match vigil {
            Some("silence") => p % 2.0 == 1.0,
            Some("long") => p >= 30.0,
            _ => true,
        })
        .collect();
    if !keep.is_empty() {
        ps = keep;
    }
    if vigil == Some("strangers") {
        let mut pick: Vec<f64> = Vec::new();
        for &p in &ps {
            if pick.iter().all(|&q| gcd(p, q) == 1.0) {
                pick.push(p);
            }
        }
        ps = pick;
    }
    let depth = s.works.depth;
    let primes = primes_for(s, hall);
    let sp = &mut s.halls[hall].spheres;
    for i in 0..count.min(ps.len()) {
        sp[i].owned = true;
        sp[i].mounted = true;
        sp[i].draft_mounted = true;
        sp[i].gears = gears_for(ps[i], depth, &primes).expect("a listed period is buildable");
        sp[i].draft_gears = sp[i].gears.clone();
    }
}

/// Reset everything bought with Lumen and start a new Night.
pub fn reset_night(s: &mut GameState) {
    s.lumen = Decimal::from(0.0);
    s.lumen_night = Decimal::from(0.0);
    s.beat = 0.0;
    s.beat_frac = 0.0;
    s.crank_lead = 0.0;
    s.night_time = 0.0;
    s.queued_engage = false;
    s.engages_this_night = 0.0;
    s.brightest = f64::NEG_INFINITY;
    s.vigil_best = f64::NEG_INFINITY;
    s.flags.remove("cometNight");
    let head = if has(s, "f.head2") {
        2
    } else if has(s, "f.head1") {
        1
    } else {
        0
    };
    let depth = match head {
        2 => 3.0,
        1 => 2.0,
        _ => 1.0,
    };
    s.works = crate::state::Works {
        mainspring: s.dawns > 0.0 || s.precessions > 0.0,
        escapement: 0.0,
        depth,
        prime3: head > 0,
    };
    for h in &mut s.halls {
        h.spheres = h.spheres.iter().map(|_| empty_sphere(depth)).collect();
    }
    let count = (match head {
        2 => 5,
        1 => 3,
        _ => 1,
    })
    .min(mounts_allowed(s, 0));
    mount_smallest(s, 0, count);
    // The TypeScript Harmonist module registers this hook (setNightTuner) when it loads, which the
    // game always does.
    if count > 1 {
        night_tuner(s, 0);
    }
    s.engages_this_night = 0.0;
    invalidate(s);
}

fn add_stars(s: &mut GameState, gain: f64) {
    let live: Vec<f64> = s.halls[0]
        .spheres
        .iter()
        .filter(|x| x.mounted)
        .map(|x| period(&x.gears))
        .collect();
    let n = jsmath::min(gain, jsmath::max(1.0, MAX_STARS - s.stars.len() as f64));
    let mut k = 0.0;
    while k < n {
        let seed =
            to_int32(s.seed) ^ imul(to_int32(s.stars.len() as f64 + 1.0), 0x85eb_ca6b_u32 as i32);
        let mut r = mulberry32(seed as u32 as f64);
        let x = r.next();
        let y = pow(r.next(), 1.3);
        let mag = 0.4 + 0.6 * r.next() + if n < gain { 1.0 } else { 0.0 };
        s.stars.push(Star {
            night: s.night,
            log_bright: s.brightest,
            periods: live.clone(),
            x,
            y,
            mag,
        });
        k += 1.0;
    }
}

/// `dawn(s, nextVigil)`.
pub fn dawn(s: &mut GameState, next_vigil: Option<&str>) -> bool {
    if !can_dawn(s) {
        return false;
    }
    let gain = dawn_gain(s);
    s.starlight += gain;
    s.starlight_age += gain;
    s.starlight_total += gain;
    s.dawns += 1.0;
    if gain > 0.0 {
        add_stars(s, gain);
    }
    s.night += 1.0;
    s.vigil = next_vigil.map(str::to_string);
    s.comet_at = -1.0;
    reset_night(s);
    true
}

pub fn node_cost(s: &GameState, id: &str) -> f64 {
    let Some(n) = node_by_id(id) else {
        return f64::INFINITY;
    };
    if has_axiom(s, "cartography") {
        (n.cost * 0.75).ceil()
    } else {
        n.cost
    }
}

pub fn node_blocker(s: &GameState, id: &str) -> Option<String> {
    let Some(n) = node_by_id(id) else {
        return Some("Unknown".into());
    };
    if s.nodes.truthy(id) {
        return Some("Lit".into());
    }
    if let Some(req) = n.requires
        && !s.nodes.truthy(req)
    {
        return Some(format!("Needs {}", node_by_id(req).expect("known").name));
    }
    if id == "a.pole" && s.nodes.len() < POLE_MIN_NODES {
        return Some(format!("Needs {POLE_MIN_NODES} other stars lit"));
    }
    None
}

/// The cheapest star that can be lit now (the first in table order among equals), if any.
pub fn cheapest_node(s: &GameState) -> Option<&'static str> {
    NODES
        .iter()
        .filter(|n| node_blocker(s, n.id).is_none() && node_cost(s, n.id) <= s.starlight)
        .min_by(|a, b| node_cost(s, a.id).total_cmp(&node_cost(s, b.id)))
        .map(|n| n.id)
}

/// Starlight to raise the Zenith one more level.
pub fn zenith_cost(s: &GameState) -> f64 {
    let long = if s.vigils_done.truthy("long") {
        econ().vigil_rewards.long_zenith
    } else {
        1.0
    };
    (econ().zenith.base / long * pow(zenith_growth(s), s.zenith)).ceil()
}

/// What the Zenith's price is multiplied by each level.
pub fn zenith_growth(s: &GameState) -> f64 {
    let e = &econ().zenith;
    if has_axiom(s, "cartography") {
        e.cartography_growth
    } else {
        e.growth
    }
}

pub fn zenith_blocker(s: &GameState) -> Option<String> {
    (!s.nodes.truthy("a.pole")).then(|| "Needs The Pole".into())
}

pub fn raise_zenith(s: &mut GameState) -> bool {
    let c = zenith_cost(s);
    if zenith_blocker(s).is_some() || s.starlight < c {
        return false;
    }
    s.starlight -= c;
    s.zenith += 1.0;
    invalidate(s);
    true
}

pub fn buy_node(s: &mut GameState, id: &str) -> bool {
    if node_blocker(s, id).is_some() {
        return false;
    }
    let c = node_cost(s, id);
    if s.starlight < c {
        return false;
    }
    s.starlight -= c;
    s.nodes.set(id);
    if id == "e.comet" {
        s.comet_at = -1.0;
    }
    invalidate(s);
    true
}

pub fn start_vigil(s: &mut GameState, id: &str) -> bool {
    if !has(s, "a.vigil") || vigil_by_id(id).is_none() || !can_dawn(s) {
        return false;
    }
    dawn(s, Some(id));
    true
}

/// Polestars this Age earns for each `full_age_sec` it lasts, from its brightest chord and the
/// Vigil ranks kept.
pub fn polestar_rate(s: &GameState) -> f64 {
    let p = &econ().polestar;
    if !(s.brightest_age > p.offset) {
        return 0.0;
    }
    let rate = if p.exp_div > 0.0 {
        p.exp_rate * pow(10.0, (s.brightest_age - p.exp_at) / p.exp_div)
    } else {
        pow((s.brightest_age - p.offset) / p.div, p.power)
    };
    rate * rank_bonus(s)
}

/// The Age's length in units of `full_age_sec`.
pub fn age_share(s: &GameState) -> f64 {
    let full = econ().polestar.full_age_sec;
    if full > 0.0 {
        jsmath::max(0.0, s.age_time) / full
    } else {
        1.0
    }
}

pub fn polestar_gain(s: &GameState) -> f64 {
    (polestar_rate(s) * age_share(s)).floor()
}

pub fn can_precess(s: &GameState) -> bool {
    has(s, "a.pole") && polestar_gain(s) >= 1.0
}

pub fn precess(s: &mut GameState) -> bool {
    if !can_precess(s) {
        return false;
    }
    let gain = polestar_gain(s);
    s.polestars += gain;
    s.polestars_total += gain;
    s.precessions += 1.0;
    s.age += 1.0;
    s.best_age_starlight = jsmath::max(s.best_age_starlight, s.starlight_age);
    s.starlight = if has_axiom(s, "memory") {
        (0.1 * s.best_age_starlight).floor()
    } else {
        0.0
    };
    s.starlight_age = 0.0;
    s.age_time = 0.0;
    s.zenith = 0.0;
    let mut keep: Record<bool> = Record::new();
    for n in NODES {
        if n.c == Constellation::Automaton && s.nodes.truthy(n.id) {
            keep.set(n.id);
        }
    }
    s.nodes = keep;
    s.vigil = None;
    s.brightest_age = f64::NEG_INFINITY;
    s.night += 1.0;
    s.comet_at = -1.0;
    reset_night(s);
    true
}

/// Polestar price of Hall `h` (infinite for a Hall that does not exist).
pub fn hall_cost(h: usize) -> f64 {
    match econ().hall_costs.get(h) {
        Some(&c) if h < HALLS.len() => c,
        _ => f64::INFINITY,
    }
}

/// Polestar price of an Axiom (infinite for one that does not exist).
pub fn axiom_cost(id: &str) -> f64 {
    let c = &econ().axiom_costs;
    match id {
        "p11" => c.p11,
        "p13" => c.p13,
        "lim12" => c.lim12,
        "lim16" => c.lim16,
        "memory" => c.memory,
        "sympathy" => c.sympathy,
        "perpetual" => c.perpetual,
        "cartography" => c.cartography,
        _ => f64::INFINITY,
    }
}

pub fn buy_hall(s: &mut GameState, h: usize) -> bool {
    let cost = hall_cost(h);
    if h >= HALLS.len() || s.halls[h].owned || s.polestars < cost {
        return false;
    }
    s.polestars -= cost;
    s.halls[h].owned = true;
    invalidate(s);
    true
}

pub fn buy_axiom(s: &mut GameState, id: &str) -> bool {
    if axiom_by_id(id).is_none() {
        return false;
    }
    let cost = axiom_cost(id);
    if s.axioms.truthy(id) || s.polestars < cost {
        return false;
    }
    if id == "lim16" && !s.axioms.truthy("lim12") {
        return false;
    }
    if id == "p13" && !s.axioms.truthy("p11") {
        return false;
    }
    s.polestars -= cost;
    s.axioms.set(id);
    invalidate(s);
    true
}

#[derive(Clone, Debug, PartialEq)]
pub struct Coverage {
    /// Keys in the order first found (a JavaScript Set).
    pub covered: Vec<String>,
    pub total: usize,
}

/// Which of the 79 resonances the current drafts of all Halls would sound together.
pub fn great_chord_coverage(s: &GameState, use_draft: bool) -> Coverage {
    let mut ps: Vec<f64> = Vec::new();
    for h in &s.halls {
        if !h.owned {
            continue;
        }
        for x in &h.spheres {
            if x.owned
                && (if use_draft {
                    x.draft_mounted
                } else {
                    x.mounted
                })
            {
                let p = period(if use_draft { &x.draft_gears } else { &x.gears });
                if !ps.contains(&p) {
                    ps.push(p);
                }
            }
        }
    }
    let mut covered: Vec<String> = Vec::new();
    for i in 0..ps.len() {
        for j in 0..i {
            if let Some(r) = ratio_key(ps[i], ps[j])
                && r.a <= 16.0
                && !covered.contains(&r.key)
            {
                covered.push(r.key);
            }
        }
    }
    Coverage {
        covered,
        total: all_res().len(),
    }
}
