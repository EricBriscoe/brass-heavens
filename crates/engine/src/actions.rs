//! Buying, the Workbench draft and Engage (`src/engine/actions.ts`).

use crate::cache::invalidate;
use crate::content::halls::HALLS;
use crate::content::vigils::vigil_by_id;
use crate::decimal::{Decimal, js_number_to_string};
use crate::derived::{
    BuyItem, blocker, cost_of, mass_growth, mounts_allowed, period, periods_list, primes_for,
};
use crate::jsmath::log10;
use crate::math::gcd;
use crate::state::GameState;

pub fn can_afford(s: &GameState, item: &BuyItem) -> bool {
    s.lumen.gte(cost_of(s, item))
}

fn set_depth(s: &mut GameState, depth: f64) {
    s.works.depth = depth;
    for h in &mut s.halls {
        for sp in &mut h.spheres {
            while (sp.gears.len() as f64) < depth {
                sp.gears.push(1.0);
            }
            while (sp.draft_gears.len() as f64) < depth {
                sp.draft_gears.push(1.0);
            }
        }
    }
}

/// Gears (ascending primes, padded with 1) for a period, or None if it cannot be built.
pub fn gears_for(p: f64, depth: f64, primes: &[f64]) -> Option<Vec<f64>> {
    let mut out: Vec<f64> = Vec::new();
    let mut n = p;
    for q in [2.0, 3.0, 5.0, 7.0, 11.0, 13.0] {
        while n % q == 0.0 {
            if !primes.contains(&q) {
                return None;
            }
            out.push(q);
            n /= q;
        }
    }
    if n != 1.0 || out.len() as f64 > depth {
        return None;
    }
    while (out.len() as f64) < depth {
        out.push(1.0);
    }
    Some(out)
}

/// Smallest buildable period not used by another draft-mounted sphere in the Hall.
pub fn free_period(s: &GameState, hall: usize, except: usize) -> Option<f64> {
    let used: Vec<f64> = s.halls[hall]
        .spheres
        .iter()
        .enumerate()
        .filter(|&(i, x)| i != except && x.owned && x.draft_mounted)
        .map(|(_, x)| period(&x.draft_gears))
        .collect();
    periods_list(s, hall)
        .into_iter()
        .find(|p| !used.contains(p))
}

fn apply(s: &mut GameState, item: &BuyItem) {
    match *item {
        BuyItem::Mainspring => s.works.mainspring = true,
        BuyItem::Escapement => s.works.escapement += 1.0,
        BuyItem::Depth => set_depth(s, s.works.depth + 1.0),
        BuyItem::Prime3 => s.works.prime3 = true,
        BuyItem::Sphere { hall, sphere } => {
            s.halls[hall].spheres[sphere].owned = true;
            let mounted = s.halls[hall]
                .spheres
                .iter()
                .filter(|x| x.owned && x.draft_mounted)
                .count();
            let p = free_period(s, hall, sphere);
            let allowed = mounts_allowed(s, hall);
            let gears = p.and_then(|p| gears_for(p, s.works.depth, &primes_for(s, hall)));
            let sp = &mut s.halls[hall].spheres[sphere];
            sp.draft_mounted = mounted < allowed && p.is_some();
            if p.is_some() {
                sp.draft_gears = gears.expect("a free period is buildable");
            }
        }
        BuyItem::Mass { hall, sphere } => s.halls[hall].spheres[sphere].mass_level += 1.0,
    }
    invalidate(s);
}

pub fn buy(s: &mut GameState, item: &BuyItem) -> bool {
    if blocker(s, item).is_some() {
        return false;
    }
    let c = cost_of(s, item);
    if s.lumen.lt(c) {
        return false;
    }
    s.lumen = s.lumen - c;
    apply(s, item);
    true
}

/// Buy as many levels as affordable (mass and escapement). Returns levels bought.
pub fn buy_max(s: &mut GameState, item: &BuyItem) -> f64 {
    if let BuyItem::Mass { hall, sphere } = *item {
        if blocker(s, item).is_some() {
            return 0.0;
        }
        let g = mass_growth(s);
        let c0 = cost_of(s, item);
        if s.lumen.lt(c0) {
            return 0.0;
        }
        // sum_{k<n} c0 g^k = c0 (g^n - 1)/(g - 1) <= lumen
        let mut n = ((s.lumen * (g - 1.0) / c0 + Decimal::from(1.0)).log10() / log10(g)).floor();
        let total =
            |k: f64| c0 * (Decimal::pow(g, k) - Decimal::from(1.0)) / Decimal::from(g - 1.0);
        while n > 0.0 && total(n).gt(s.lumen) {
            n -= 1.0;
        }
        if n <= 0.0 {
            return 0.0;
        }
        s.lumen = (s.lumen - total(n)).max(Decimal::from(0.0));
        s.halls[hall].spheres[sphere].mass_level += n;
        invalidate(s);
        return n;
    }
    let mut n = 0.0;
    while n < 10000.0 && buy(s, item) {
        n += 1.0;
    }
    n
}

pub fn set_gear(s: &mut GameState, hall: usize, sphere: usize, slot: usize, prime: f64) {
    let sp = &mut s.halls[hall].spheres[sphere];
    if slot >= sp.draft_gears.len() {
        return;
    }
    sp.draft_gears[slot] = prime;
}

pub fn set_draft_period(s: &mut GameState, hall: usize, sphere: usize, p: f64) -> bool {
    let Some(g) = gears_for(p, s.works.depth, &primes_for(s, hall)) else {
        return false;
    };
    s.halls[hall].spheres[sphere].draft_gears = g;
    true
}

pub fn toggle_mount(s: &mut GameState, hall: usize, sphere: usize) {
    let sp = &mut s.halls[hall].spheres[sphere];
    if !sp.owned {
        return;
    }
    sp.draft_mounted = !sp.draft_mounted;
    if sp.draft_mounted {
        let mine = period(&sp.draft_gears);
        let used = s.halls[hall].spheres.iter().enumerate().any(|(i, x)| {
            i != sphere && x.owned && x.draft_mounted && period(&x.draft_gears) == mine
        });
        if used && let Some(p) = free_period(s, hall, sphere) {
            set_draft_period(s, hall, sphere, p);
        }
    }
}

/// Whether sphere `i` of Hall `h` could go on period `p` without [`validate_draft`] objecting to
/// that period: its gears can be cut, no other sphere mounted in the draft is on it, and the Vigil
/// allows it. Other spheres' periods only count while they are mounted in the draft.
pub fn period_allowed(s: &GameState, h: usize, i: usize, p: f64) -> bool {
    if gears_for(p, s.works.depth, &primes_for(s, h)).is_none() {
        return false;
    }
    let others: Vec<f64> = s.halls[h]
        .spheres
        .iter()
        .enumerate()
        .filter(|&(j, x)| j != i && x.owned && x.draft_mounted)
        .map(|(_, x)| period(&x.draft_gears))
        .collect();
    if others.contains(&p) {
        return false;
    }
    match s.vigil.as_deref().and_then(vigil_by_id).map(|v| v.id) {
        Some("silence") => p % 2.0 != 0.0,
        Some("long") => p >= 30.0,
        Some("strangers") => others.iter().all(|&q| gcd(p, q) == 1.0),
        _ => true,
    }
}

/// Reasons the draft cannot be engaged; empty when valid.
pub fn validate_draft(s: &GameState) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let vigil = s.vigil.as_deref().and_then(vigil_by_id).map(|v| v.id);
    let mut any = 0;
    for (hi, h) in s.halls.iter().enumerate() {
        if !h.owned {
            continue;
        }
        let hall = &HALLS[hi];
        let allowed = primes_for(s, hi);
        let mounted: Vec<_> = h
            .spheres
            .iter()
            .filter(|x| x.owned && x.draft_mounted)
            .collect();
        any += mounted.len();
        let place = if hi == 0 {
            String::new()
        } else {
            format!(" in the {}", hall.name)
        };
        let ps: Vec<f64> = mounted.iter().map(|x| period(&x.draft_gears)).collect();
        let mut seen: Vec<f64> = Vec::new();
        for &p in &ps {
            if seen.contains(&p) {
                out.push(format!(
                    "Two spheres share period {}{place}.",
                    js_number_to_string(p)
                ));
            }
            seen.push(p);
        }
        let mut gears: Vec<f64> = Vec::new();
        for x in &mounted {
            for &g in &x.draft_gears {
                if g != 1.0 && !gears.contains(&g) {
                    gears.push(g);
                }
            }
        }
        for &g in &gears {
            if g == 2.0 && hall.no_two {
                out.push(format!("The {} forbids the 2-gear.", hall.name));
            } else if !allowed.contains(&g) {
                out.push(format!(
                    "The {}-gear is not cut yet.",
                    js_number_to_string(g)
                ));
            }
        }
        if mounted.len() > mounts_allowed(s, hi) {
            out.push(format!(
                "At most {} spheres may be mounted{place}.",
                mounts_allowed(s, hi)
            ));
        }
        if vigil == Some("silence") && gears.contains(&2.0) {
            out.push("Silence: no 2-gear may be used.".into());
        }
        if vigil == Some("long") && ps.iter().any(|&p| p < 30.0) {
            out.push("The Long Count: every period must be at least 30.".into());
        }
        if vigil == Some("strangers") {
            'outer: for i in 0..ps.len() {
                for j in 0..i {
                    if gcd(ps[i], ps[j]) > 1.0 {
                        out.push(format!(
                            "Strangers: periods {} and {} share a factor.",
                            js_number_to_string(ps[j]),
                            js_number_to_string(ps[i])
                        ));
                        break 'outer;
                    }
                }
            }
        }
    }
    if any == 0 {
        out.push("Mount at least one sphere.".into());
    }
    if vigil == Some("still") && s.engages_this_night >= 3.0 {
        out.push("The Still Hand: no Engages left tonight.".into());
    }
    let mut unique: Vec<String> = Vec::new();
    for m in out {
        if !unique.contains(&m) {
            unique.push(m);
        }
    }
    unique
}

/// True when the live tuning (or the draft) breaks the current Vigil's rule.
pub fn vigil_broken(s: &GameState, use_draft: bool) -> bool {
    let Some(v) = s.vigil.as_deref() else {
        return false;
    };
    for (hi, h) in s.halls.iter().enumerate() {
        if !h.owned {
            continue;
        }
        let mounted: Vec<_> = h
            .spheres
            .iter()
            .filter(|x| {
                x.owned
                    && (if use_draft {
                        x.draft_mounted
                    } else {
                        x.mounted
                    })
            })
            .collect();
        let gears: Vec<&Vec<f64>> = mounted
            .iter()
            .map(|x| if use_draft { &x.draft_gears } else { &x.gears })
            .collect();
        let ps: Vec<f64> = gears.iter().map(|g| period(g)).collect();
        if v == "three" && mounted.len() > mounts_allowed(s, hi) {
            return true;
        }
        if v == "silence" && gears.iter().any(|g| g.contains(&2.0)) {
            return true;
        }
        if v == "long" && ps.iter().any(|&p| p < 30.0) {
            return true;
        }
        if v == "strangers" {
            for i in 0..ps.len() {
                for j in 0..i {
                    if gcd(ps[i], ps[j]) > 1.0 {
                        return true;
                    }
                }
            }
        }
    }
    false
}

pub fn draft_changed(s: &GameState) -> bool {
    s.halls.iter().any(|h| {
        h.spheres.iter().any(|x| {
            x.owned
                && (x.mounted != x.draft_mounted
                    || (x.draft_mounted && period(&x.gears) != period(&x.draft_gears)))
        })
    })
}

/// Apply the draft in every Hall and start a new Epoch.
pub fn engage(s: &mut GameState) -> bool {
    if !validate_draft(s).is_empty() {
        return false;
    }
    for h in &mut s.halls {
        for x in &mut h.spheres {
            x.mounted = x.owned && x.draft_mounted;
            x.gears = x.draft_gears.clone();
        }
    }
    s.beat = 0.0;
    s.beat_frac = 0.0;
    s.crank_lead = 0.0;
    s.engages_this_night += 1.0;
    s.queued_engage = false;
    invalidate(s);
    true
}

/// Discard the draft and copy the live tuning back.
pub fn reset_draft(s: &mut GameState) {
    for h in &mut s.halls {
        for x in &mut h.spheres {
            x.draft_mounted = x.mounted;
            x.draft_gears = x.gears.clone();
        }
    }
}

pub fn queue_engage(s: &mut GameState, on: bool) {
    s.queued_engage = on && validate_draft(s).is_empty();
}
