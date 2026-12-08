//! Auto-buyers, the comet-catcher and the automation gates (`src/engine/automation.ts`).

use crate::actions::{buy, draft_changed, engage, validate_draft};
use crate::decimal::Decimal;
use crate::derived::{
    BuyItem, blocker, comet_window_sec, comets_on, cost_of, has, tempo, vigil_max_rank, vigil_rank,
};
use crate::jsmath;
use crate::live::live;
use crate::state::GameState;

const MASS_SHARE: f64 = 0.25;
const MAX_BUYS: usize = 400;

fn works_items(s: &GameState) -> Vec<BuyItem> {
    let mut out = vec![BuyItem::Mainspring, BuyItem::Prime3, BuyItem::Depth];
    for (hi, h) in s.halls.iter().enumerate() {
        if !h.owned {
            continue;
        }
        if let Some(next) = h.spheres.iter().position(|x| !x.owned) {
            out.push(BuyItem::Sphere {
                hall: hi,
                sphere: next,
            });
        }
    }
    out.push(BuyItem::Escapement);
    out
}

/// Grand Conjunctions the Comet-catcher looks ahead through before giving up on a comet.
const MAX_CATCH_CYCLES: f64 = 1e6;

/// Auto-buyers (Apprentice: mass; Journeyman: works). Safe to run offline.
pub fn auto_buy(s: &mut GameState) {
    if has(s, "a.journeyman") && s.auto.works {
        let mut progress = true;
        let mut n = 0;
        while progress && {
            let ok = n < 50;
            n += 1;
            ok
        } {
            progress = false;
            for it in works_items(s) {
                if blocker(s, &it).is_none() && buy(s, &it) {
                    progress = true;
                }
            }
        }
    }
    if has(s, "a.apprentice") && s.auto.mass {
        let mut items: Vec<BuyItem> = Vec::new();
        for (hi, h) in s.halls.iter().enumerate() {
            if !h.owned {
                continue;
            }
            for (i, x) in h.spheres.iter().enumerate() {
                if x.owned {
                    items.push(BuyItem::Mass {
                        hall: hi,
                        sphere: i,
                    });
                }
            }
        }
        if items.is_empty() || blocker(s, &items[0]).is_some() {
            return;
        }
        for _ in 0..MAX_BUYS {
            let mut best: Option<(BuyItem, Decimal)> = None;
            for it in &items {
                let c = cost_of(s, it);
                if best.as_ref().is_none_or(|(_, b)| c.lt(*b)) {
                    best = Some((*it, c));
                }
            }
            let Some((best, best_cost)) = best else {
                break;
            };
            if best_cost.gt(s.lumen * MASS_SHARE) {
                break;
            }
            buy(s, &best);
        }
    }
}

/// Comet-catcher (foreground only): if no Grand Conjunction will land in the next comet window,
/// re-engage the live tuning at the moment that puts one in the middle of it.
pub fn comet_catch(s: &mut GameState) -> bool {
    if !has(s, "a.comet")
        || !s.auto.comet_catch
        || !comets_on(s)
        || s.comet_at < 0.0
        || s.comet_hit
        || !auto_engage_allowed(s)
    {
        return false;
    }
    let t = tempo(s);
    let l = live(s).engage_l;
    if !(t > 0.0) || l == f64::INFINITY || draft_changed(s) || !validate_draft(s).is_empty() {
        return false;
    }
    let w = comet_window_sec(s);
    let start = s.comet_at - s.clock;
    if start + w <= 0.0 {
        return false;
    }
    let cycle = l / t;
    if cycle <= w * 0.5 {
        return false; // Grand Conjunctions come often enough on their own
    }
    let to_next = (l - (s.beat % l) + s.crank_lead - s.beat_frac) / t;
    let mut k = 0.0;
    while to_next + k * cycle < start + w {
        if to_next + k * cycle >= jsmath::max(0.0, start) {
            return false;
        }
        k += 1.0;
        // A real comet is at most one interval away: a few hundred cycles (a cycle is over half a
        // window). Further out (a crafted comet time) TypeScript scans on, perhaps forever, to the
        // same answer: the window is more than a cycle away, so there is nothing to engage for.
        if k > MAX_CATCH_CYCLES {
            return false;
        }
    }
    let lead = start + w / 2.0 - cycle; // engage resets the beat, so the next GC is one cycle away
    if lead <= 0.0 && lead > -w / 4.0 {
        return engage(s);
    }
    false
}

/// Automation may engage on its own (never during The Still Hand, whose Engages are the player's).
pub fn auto_engage_allowed(s: &GameState) -> bool {
    s.vigil.as_deref() != Some("still")
}

/// The Harmonist may retune on its own (never in Fog, which forbids it).
pub fn auto_harmonist_allowed(s: &GameState) -> bool {
    s.vigil.as_deref() != Some("fog")
}

/// Auto-Dawn may fire: it is bought and on, and no Vigil with a rank left to keep is under way.
pub fn auto_dawn_allowed(s: &GameState) -> bool {
    has(s, "a.dawn")
        && s.auto.dawn
        && !s
            .vigil
            .as_deref()
            .is_some_and(|v| !v.is_empty() && vigil_rank(s, v) < vigil_max_rank())
}
