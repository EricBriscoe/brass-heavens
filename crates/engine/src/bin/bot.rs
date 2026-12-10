//! Balance bot (a port of `sim/bot.ts`, last at de95a17): plays the real engine with a greedy buyer, the Harmonist, and simple
//! prestige rules, then prints when each pacing milestone of spec 6.1 happened.
//!
//! Run: `cargo run -p brass-engine --release --bin bot [-- hours] [-v] [--seconds]`
//! (the workspace release profile optimizes for size, for the wasm game; with
//! `CARGO_PROFILE_RELEASE_OPT_LEVEL=3` the 10-hour game runs about twice as fast).
//! As in TypeScript, the first argument is the hours: `-v` alone means NaN hours.
//! Environment: `ECON` (JSON patch of the economy, one level deep), `DAWN_AFTER` (seconds: Dawn
//! as soon as it pays after that long, instead of when the Night's Starlight lights the next star),
//! `CADENCE` (`NxM`: play N sessions a day of M minutes and be away the rest, as a person does;
//! time away runs through the game's own offline catch-up), `OPENING` (minutes of the first
//! session), `VIGIL_PROBE` (before each Precession, print how bright each Vigil gets from there),
//! `NO_RANKS` (keep each Vigil once and leave its further ranks, as a player who ignores them would),
//! `ABLATE` (comma-separated Ages, or `end` for once every Hall is open: before the Precession that
//! ends each, print what every star, Axiom, Hall and Vigil reward is worth to a fresh Night), `BAN`
//! (comma-separated stars and Axioms to leave unbought), `AWAY` (`K:H`: every K days, stay away H
//! hours longer overnight), `SNAPSHOT` (file for the final export string). Milestones are in calendar time;
//! `--seconds` adds the exact time of each.

// As in the engine: `!(x > 0)` keeps JavaScript's NaN handling, and index loops mirror the TS.
#![allow(clippy::neg_cmp_op_on_partial_ord, clippy::needless_range_loop)]

use brass_engine::actions::{buy, engage};
use brass_engine::advance::{AdvanceOpts, advance_time, catch_up};
use brass_engine::automation::{auto_buy, comet_catch};
use brass_engine::cache::invalidate;
use brass_engine::content::economy::{Econ, econ, set_econ};
use brass_engine::content::vigils::{VIGILS, VigilDef};
use brass_engine::decimal::{Decimal, js_number_to_string, js_to_fixed};
use brass_engine::derived::{
    BuyItem, blocker, comets_on, cost_of, depth_cap, has, limit, primes_unlocked, tempo,
    vigil_next_goal, vigil_rank, zenith_log,
};
use brass_engine::harmonist::{Goal, apply_periods, harmonize};
use brass_engine::jsmath::{self, log10, pow, string_to_number};
use brass_engine::live::live;
use brass_engine::math::log_add;
use brass_engine::prestige::{
    axiom_cost, buy_axiom, buy_hall, buy_node, can_dawn, can_precess, dawn, dawn_gain, hall_cost,
    node_blocker, node_cost, polestar_gain, precess, raise_zenith, reset_night, start_vigil,
    zenith_blocker, zenith_cost,
};
use brass_engine::save::{deserialize, export_string, serialize};
use brass_engine::state::{GameState, new_game};
use brass_engine::tuning::avg_per_beat;
use std::collections::HashMap;

/// `BAN`: stars and Axioms the bot leaves unbought, to measure a game without them.
fn banned(id: &str) -> bool {
    static BAN: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    BAN.get_or_init(|| {
        std::env::var("BAN")
            .map(|b| b.split(',').map(str::to_string).collect())
            .unwrap_or_default()
    })
    .iter()
    .any(|b| b == id)
}

fn fmt_t(t: f64) -> String {
    format!(
        "{}h{:0>2}m",
        js_number_to_string((t / 3600.0).floor()),
        js_number_to_string(((t % 3600.0) / 60.0).floor())
    )
}

fn days(t: f64) -> String {
    format!("day {:>4.1}", t / 86400.0)
}

fn rate_log(st: &GameState) -> f64 {
    let mut r = f64::NEG_INFINITY;
    for h in &live(st).halls {
        r = log_add(r, avg_per_beat(&h.c));
    }
    r + log10(jsmath::max(tempo(st), 1e-9))
}

fn num(x: f64) -> String {
    js_number_to_string(x)
}

const NODE_ORDER: [&str; 41] = [
    "g.third",
    "e.spring1",
    "l.senarius",
    "g.fifth",
    "f.heavy1",
    "a.apprentice",
    "f.s7",
    "l.attune1",
    "e.long1",
    "f.head1",
    "e.comet",
    "a.harm1",
    "a.journeyman",
    "g.deep1",
    "a.vigil",
    "g.seventh",
    "l.octonary",
    "f.s8",
    "e.spring2",
    "f.heavy2",
    "l.attune2",
    "e.tails",
    "e.long2",
    "f.head2",
    "l.overtones",
    "a.harm2",
    "l.decad",
    "g.deep2",
    "f.s9",
    "e.bright",
    "f.assay",
    "e.long3",
    "e.spring3",
    "l.attune3",
    "a.comet",
    "f.heavy3",
    "a.harm3",
    "a.dawn",
    "g.deep3",
    "f.s10",
    "a.pole",
];

enum Ps {
    Hall(usize),
    Axiom(&'static str),
}

/// The order the bot buys Halls and Axioms in; `PS_ORDER` (comma-separated: `hall1`..`hall3` and
/// Axiom ids) replaces it.
fn ps_order() -> &'static [Ps] {
    static ORDER: std::sync::OnceLock<Vec<Ps>> = std::sync::OnceLock::new();
    ORDER.get_or_init(|| {
        let text = std::env::var("PS_ORDER").unwrap_or_else(|_| {
            "hall1,memory,lim12,p11,lim16,cartography,sympathy,p13,perpetual,hall2,hall3".into()
        });
        text.split(',')
            .map(|x| match x.strip_prefix("hall") {
                Some(h) => Ps::Hall(h.parse().expect("hall number")),
                None => Ps::Axiom(x.to_string().leak()),
            })
            .collect()
    })
}

struct Bot {
    s: GameState,
    t: f64,
    ms: Vec<(&'static str, f64)>,
    en_cache: HashMap<(BuyItem, u64), (f64, f64)>,
    /// What each Vigil last reached within its rule, and the brightest chord ever sounded then.
    vigil_seen: HashMap<&'static str, (f64, f64)>,
    /// The brightest chord ever sounded, less what the Zenith added (a Vigil has no Zenith).
    bare_ever: f64,
    verbose: bool,
}

impl Bot {
    fn note_bare(&mut self) {
        if self.s.vigil.is_none() {
            self.bare_ever = jsmath::max(self.bare_ever, self.s.brightest - zenith_log(&self.s));
        }
    }

    fn mark(&mut self, name: &'static str) {
        if !self.ms.iter().any(|m| m.0 == name) {
            self.ms.push((name, self.t));
        }
    }

    fn retune(s: &mut GameState, budget: f64) {
        for i in 0..s.halls.len() {
            if s.halls[i].owned && s.halls[i].spheres.iter().any(|x| x.owned) {
                harmonize(s, i, budget, Goal::Income, 300.0, None);
            }
        }
        // The Still Hand allows three Engages a Night: spend them at set times (`still_hand`),
        // not on every purchase.
        if s.vigil.as_deref() != Some("still") {
            engage(s);
        }
    }

    /// Under The Still Hand, engage what has been built so far at 5, 15 and 25 minutes.
    fn still_hand(&mut self) {
        const DUE: [f64; 3] = [300.0, 900.0, 1500.0];
        let s = &mut self.s;
        if s.vigil.as_deref() != Some("still") {
            return;
        }
        let used = s.engages_this_night as usize;
        if used < DUE.len() && s.night_time >= DUE[used] {
            for i in 0..s.halls.len() {
                if s.halls[i].owned && s.halls[i].spheres.iter().any(|x| x.owned) {
                    harmonize(s, i, 2500.0 * budget_mult(), Goal::Income, 300.0, None);
                }
            }
            if !engage(s) {
                // Nothing new to engage: count the slot as used so the next one can come.
                s.engages_this_night += 1.0;
            }
        }
    }

    fn enablers(&self) -> Vec<BuyItem> {
        let s = &self.s;
        let mut out = vec![BuyItem::Mainspring, BuyItem::Prime3];
        for (hall, h) in s.halls.iter().enumerate() {
            if !h.owned {
                continue;
            }
            if let Some(sphere) = h.spheres.iter().position(|x| !x.owned) {
                out.push(BuyItem::Sphere { hall, sphere });
            }
        }
        out.push(BuyItem::Depth);
        out.retain(|it| blocker(s, it).is_none());
        out
    }

    fn enabler_gain(&mut self, it: BuyItem) -> f64 {
        let key = (it, self.s.night.to_bits());
        if let Some(&(at, gain)) = self.en_cache.get(&key)
            && self.t - at < 120.0
        {
            return gain;
        }
        let mut c = deserialize(&serialize(&self.s)).expect("own save");
        c.lumen = cost_of(&c, &it) + Decimal::from(1.0);
        let base = pow(10.0, rate_log(&c));
        buy(&mut c, &it);
        if it != BuyItem::Mainspring {
            for i in 0..c.halls.len() {
                if c.halls[i].owned && c.halls[i].spheres.iter().any(|x| x.owned) {
                    harmonize(&mut c, i, 800.0, Goal::Income, 300.0, None);
                }
            }
            engage(&mut c);
        }
        // Depth and wheels pay off later, through spheres they unlock.
        let floor = if matches!(it, BuyItem::Depth | BuyItem::Prime3) {
            base * 0.3
        } else {
            0.0
        };
        let gain = jsmath::max(pow(10.0, rate_log(&c)) - base, floor);
        self.en_cache.insert(key, (self.t, gain));
        gain
    }

    /// Once the last Axioms are in reach, build the other Halls toward the Great Chord.
    fn build_for_ending(&mut self) {
        if limit(&self.s) < 12.0 || !self.s.halls[1].owned {
            return;
        }
        // `WANT`: spheres to buy in each Hall.
        let want: Vec<usize> = std::env::var("WANT")
            .map(|w| w.split(',').map(|x| x.parse().expect("WANT")).collect())
            .unwrap_or_else(|_| vec![10, 10, 10, 6]);
        for _ in 0..40 {
            let mut bought = false;
            for hi in 1..self.s.halls.len() {
                let h = &self.s.halls[hi];
                if !h.owned {
                    continue;
                }
                let n = h.spheres.iter().filter(|x| x.owned).count();
                if n >= want[hi] {
                    continue;
                }
                let it = BuyItem::Sphere {
                    hall: hi,
                    sphere: n,
                };
                if blocker(&self.s, &it).is_none() && buy(&mut self.s, &it) {
                    bought = true;
                }
            }
            if !bought {
                break;
            }
            Self::retune(&mut self.s, 2500.0);
        }
    }

    fn shop(&mut self) {
        self.build_for_ending();
        let mut rate = pow(10.0, rate_log(&self.s));
        let mut mass_gain: HashMap<(usize, usize), f64> = HashMap::new();
        for _ in 0..80 {
            let mut items = self.enablers();
            items.push(BuyItem::Escapement);
            for (hall, h) in self.s.halls.iter().enumerate() {
                for (sphere, x) in h.spheres.iter().enumerate() {
                    if h.owned && x.owned && x.mounted {
                        items.push(BuyItem::Mass { hall, sphere });
                    }
                }
            }
            let mut best: Option<BuyItem> = None;
            let mut best_score = f64::INFINITY;
            for it in items {
                if blocker(&self.s, &it).is_some() {
                    continue;
                }
                let cost = cost_of(&self.s, &it);
                let gain = match it {
                    BuyItem::Mass { hall, sphere } => {
                        *mass_gain.entry((hall, sphere)).or_insert_with(|| {
                            let s = &mut self.s;
                            let base = rate_log(s);
                            s.halls[hall].spheres[sphere].mass_level += 1.0;
                            invalidate(s);
                            let g = if s.halls[hall].spheres[sphere].mounted {
                                pow(10.0, rate_log(s)) - pow(10.0, base)
                            } else {
                                0.0
                            };
                            s.halls[hall].spheres[sphere].mass_level -= 1.0;
                            invalidate(s);
                            g
                        })
                    }
                    BuyItem::Escapement => rate * 0.2,
                    BuyItem::Mainspring => 1e9,
                    _ => self.enabler_gain(it),
                };
                if !(gain > 0.0) {
                    continue;
                }
                let wait =
                    jsmath::max(0.0, (cost - self.s.lumen).to_number()) / jsmath::max(rate, 1e-9);
                let sc = wait + cost.to_number() / gain;
                if sc < best_score {
                    best_score = sc;
                    best = Some(it);
                }
            }
            let Some(best) = best else { break };
            if !buy(&mut self.s, &best) {
                break;
            }
            if let BuyItem::Mass { hall, sphere } = best {
                mass_gain.remove(&(hall, sphere));
            }
            if !matches!(
                best,
                BuyItem::Mass { .. } | BuyItem::Escapement | BuyItem::Mainspring
            ) {
                Self::retune(&mut self.s, 2500.0);
                self.en_cache.clear();
                mass_gain.clear();
            }
            rate = pow(10.0, rate_log(&self.s));
        }
    }

    fn spend_starlight(&mut self) {
        let mut again = true;
        while again {
            again = false;
            for id in NODE_ORDER {
                let s = &mut self.s;
                if !s.nodes.truthy(id)
                    && !banned(id)
                    && node_blocker(s, id).is_none()
                    && s.starlight >= node_cost(s, id)
                {
                    buy_node(s, id);
                    again = true;
                    break;
                }
            }
        }
        if !banned("zenith") && self.next_node_cost().is_none() {
            while raise_zenith(&mut self.s) {}
        }
    }

    /// `VIGIL_PROBE`: how bright each Vigil gets from here in half an hour and in two hours (to
    /// set the goals of its ranks), played on a copy.
    fn probe_vigils(&self) {
        let mut out = String::new();
        for v in VIGILS {
            let mut p = Bot {
                s: deserialize(&serialize(&self.s)).expect("own save"),
                t: 0.0,
                ms: Vec::new(),
                en_cache: HashMap::new(),
                vigil_seen: HashMap::new(),
                bare_ever: self.bare_ever,
                verbose: false,
            };
            start_vigil(&mut p.s, v.id);
            Self::retune(&mut p.s, 2500.0);
            let mut half = f64::NEG_INFINITY;
            for step in 1..=720 {
                advance_time(&mut p.s, 10.0, AdvanceOpts::default());
                p.s.events.clear();
                p.t += 10.0;
                p.shop();
                if step == 180 {
                    half = p.s.vigil_best;
                }
            }
            out += &format!(
                " {} {}/{}",
                v.id,
                js_to_fixed(half, 1),
                js_to_fixed(p.s.vigil_best, 1)
            );
        }
        println!(
            "VIGILPROBE age {} BC 1e{} halls {} lim {}:{}",
            num(self.s.age),
            js_to_fixed(self.s.brightest_age, 1),
            self.s.halls.iter().filter(|h| h.owned).count(),
            num(limit(&self.s)),
            out
        );
    }

    /// `ABLATE`: what each star, Axiom, Hall and Vigil reward is worth from here. A fresh Night is
    /// played on a copy without it; printed is how many orders of magnitude dimmer the brightest
    /// chord is than with everything, at 10 minutes and at an hour.
    fn probe_ablation(&self) {
        let play = |cut: &dyn Fn(&mut GameState)| {
            let mut p = Bot {
                s: deserialize(&serialize(&self.s)).expect("own save"),
                t: 0.0,
                ms: Vec::new(),
                en_cache: HashMap::new(),
                vigil_seen: HashMap::new(),
                bare_ever: self.bare_ever,
                verbose: false,
            };
            cut(&mut p.s);
            p.s.vigil = None;
            reset_night(&mut p.s);
            Self::retune(&mut p.s, 2500.0);
            let mut early = f64::NEG_INFINITY;
            for step in 1..=360 {
                advance_time(&mut p.s, 10.0, AdvanceOpts::default());
                p.s.events.clear();
                p.shop();
                if step == 60 {
                    early = p.s.brightest;
                }
            }
            (early, p.s.brightest)
        };
        let (b10, b60) = play(&|_| {});
        println!(
            "ABLATE age {} halls {} lim {}: with everything 1e{} at 10 min, 1e{} at 1 h",
            num(self.s.age),
            self.s.halls.iter().filter(|h| h.owned).count(),
            num(limit(&self.s)),
            js_to_fixed(b10, 1),
            js_to_fixed(b60, 1)
        );
        let row = |kind: &str, id: &str, r: (f64, f64)| {
            println!(
                "ABLATE   {kind} {id:<12} -{} -{}",
                js_to_fixed(b10 - r.0, 1),
                js_to_fixed(b60 - r.1, 1)
            );
        };
        let nodes: Vec<String> = self.s.nodes.keys().map(str::to_string).collect();
        for id in nodes.iter().filter(|id| self.s.nodes.truthy(id)) {
            row(
                "star",
                id,
                play(&|s| {
                    s.nodes.remove(id);
                }),
            );
        }
        let axioms: Vec<String> = self.s.axioms.keys().map(str::to_string).collect();
        for id in &axioms {
            row(
                "axiom",
                id,
                play(&|s| {
                    s.axioms.remove(id);
                }),
            );
        }
        let vigils: Vec<String> = self.s.vigils_done.keys().map(str::to_string).collect();
        for id in &vigils {
            row(
                "vigil",
                id,
                play(&|s| {
                    s.vigils_done.remove(id);
                }),
            );
        }
        for h in 1..self.s.halls.len() {
            if self.s.halls[h].owned {
                row("hall", &num(h as f64), play(&|s| s.halls[h].owned = false));
            }
        }
    }

    /// The Vigil to begin at the next Dawn: one whose next rank looks within reach, the surest
    /// first. A Vigil never tried is judged by the brightest chord of the Night; one tried before by
    /// what it reached then, plus however much brighter the machine has become since. Ranks after
    /// the first wait for the Firmament to be relit.
    fn pick_vigil(&self) -> Option<&'static VigilDef> {
        let s = &self.s;
        if !has(s, "a.vigil") {
            return None;
        }
        let relit = self.next_node_cost().is_none();
        let first_only = std::env::var("NO_RANKS").is_ok();
        VIGILS
            .iter()
            .filter_map(|v| {
                if first_only && vigil_rank(s, v.id) >= 1.0 {
                    return None;
                }
                let goal = vigil_next_goal(s, v.id)?;
                let reach = match self.vigil_seen.get(v.id) {
                    Some(&(best, at)) if relit => {
                        // Tried and still short: only worth another Night once things changed.
                        if self.bare_ever < at + 3.0 && best < goal {
                            return None;
                        }
                        best + (self.bare_ever - at)
                    }
                    Some(_) => return None,
                    None => s.brightest - zenith_log(s) - 1.0,
                };
                (goal <= reach).then_some((v, reach - goal))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|x| x.0)
    }

    /// The cheapest star that could be lit next.
    fn next_node_cost(&self) -> Option<f64> {
        let s = &self.s;
        NODE_ORDER
            .iter()
            .filter(|id| !s.nodes.truthy(id) && !banned(id) && node_blocker(s, id).is_none())
            .map(|id| node_cost(s, id))
            .min_by(f64::total_cmp)
    }

    /// Precession now would pay for the next Hall or Axiom.
    fn buys_next(&self) -> bool {
        can_precess(&self.s)
            && self
                .next_ps_cost()
                .is_some_and(|c| self.s.polestars + polestar_gain(&self.s) >= c)
    }

    /// The price of the next Hall or Axiom in the bot's order.
    fn next_ps_cost(&self) -> Option<f64> {
        let s = &self.s;
        // An Age is not ended for a small purchase: those wait for the next large one.
        let mut sum = 0.0;
        for x in ps_order() {
            let (cost, small) = match *x {
                Ps::Hall(h) if !s.halls[h].owned => (hall_cost(h), false),
                Ps::Axiom(id) if !s.axioms.truthy(id) && !banned(id) => (
                    axiom_cost(id),
                    ["memory", "perpetual", "sympathy", "cartography"].contains(&id),
                ),
                _ => continue,
            };
            sum += cost;
            if !small {
                return Some(sum);
            }
        }
        (sum > 0.0).then_some(sum)
    }

    fn spend_polestars(&mut self) {
        let s = &mut self.s;
        for x in ps_order() {
            match *x {
                Ps::Hall(h) => {
                    if !s.halls[h].owned && !buy_hall(s, h) {
                        return;
                    }
                }
                Ps::Axiom(id) => {
                    if !s.axioms.truthy(id) && !banned(id) && !buy_axiom(s, id) {
                        return;
                    }
                }
            }
        }
    }

    fn milestones(&mut self) {
        let s = &self.s;
        let primes = primes_unlocked(s);
        let lim = limit(s);
        let mut hit: Vec<&'static str> = Vec::new();
        if s.codex.values().any(|r| r.discovered) {
            hit.push("first resonance");
        }
        if primes.contains(&3.0) {
            hit.push("prime 3");
        }
        if live(s)
            .halls
            .iter()
            .find(|h| h.hall == 0)
            .is_some_and(|h| h.c.full_res_count >= 5)
        {
            hit.push("all five Limit-4 resonances in one chord");
        }
        if s.halls[0].spheres.iter().filter(|x| x.mounted).count() >= 6 {
            hit.push("six spheres");
        }
        if s.flags.truthy("dawnOpen") {
            hit.push("Dawn opens");
        }
        if primes.contains(&5.0) && lim >= 6.0 {
            hit.push("prime 5 + Limit 6");
        }
        if has(s, "a.vigil") {
            hit.push("Vigils open");
        }
        if primes.contains(&7.0) && lim >= 8.0 {
            hit.push("prime 7 + Limit 8");
        }
        if s.precessions >= 1.0 {
            hit.push("first Precession");
        }
        let halls = s.halls.iter().filter(|h| h.owned).count();
        if halls >= 2 {
            hit.push("second Hall");
        }
        if lim >= 12.0 {
            hit.push("Limit 12");
        }
        if halls >= 3 {
            hit.push("third Hall");
        }
        if halls >= 4 {
            hit.push("fourth Hall");
        }
        if lim == 16.0 && primes.contains(&13.0) {
            hit.push("Limit 16 + primes 11, 13");
        }
        if s.ended {
            hit.push("THE GREAT CHORD");
        }
        for name in hit {
            self.mark(name);
        }
    }

    /// Returns true once the endgame tuning is engaged.
    fn try_endgame(&mut self) -> bool {
        let s = &mut self.s;
        if !s.halls.iter().all(|h| h.owned)
            || limit(s) != 16.0
            || !primes_unlocked(s).contains(&13.0)
            || s.works.depth < 4.0
        {
            return false;
        }
        let owned = |s: &GameState, h: usize| -> Vec<usize> {
            (0..s.halls[h].spheres.len())
                .filter(|&i| s.halls[h].spheres[i].owned)
                .collect()
        };
        let (b, g, j, go) = (owned(s, 0), owned(s, 1), owned(s, 2), owned(s, 3));
        if b.len() < 8 || g.len() < 8 || j.is_empty() || go.is_empty() {
            return false;
        }
        // Brass sounds the evens and Glass the odds, which together hold every resonance; the
        // spheres left over, and all of Jet and Gold, add mass on the periods that remain.
        let take = |v: &[usize], n: usize| v[v.len() - n.min(v.len())..].to_vec();
        const EVENS: [f64; 10] = [2.0, 4.0, 6.0, 8.0, 10.0, 12.0, 14.0, 16.0, 15.0, 13.0];
        const ODDS: [f64; 10] = [1.0, 3.0, 5.0, 7.0, 9.0, 11.0, 13.0, 15.0, 16.0, 14.0];
        const HIGH: [f64; 10] = [16.0, 15.0, 14.0, 13.0, 12.0, 11.0, 10.0, 9.0, 8.0, 7.0];
        let full = std::env::var("ENDGAME_MIN").is_err();
        let n = |v: &[usize], min: usize, max: usize| if full { v.len().min(max) } else { min };
        let (nb, ng, nj, ngo) = (n(&b, 8, 10), n(&g, 8, 10), n(&j, 1, 10), n(&go, 1, 6));
        apply_periods(s, 0, &take(&b, nb), &EVENS[..nb]);
        apply_periods(s, 1, &take(&g, ng), &ODDS[..ng]);
        apply_periods(s, 2, &take(&j, nj), &HIGH[..nj]);
        apply_periods(s, 3, &take(&go, ngo), &HIGH[..ngo]);
        if engage(s) {
            println!(
                "{} endgame tuning engaged, tempo {}",
                fmt_t(self.t),
                js_to_fixed(tempo(s), 0)
            );
            return true;
        }
        false
    }
}

/// `ECON` patches the economy one level deep, as the TypeScript bot does.
fn econ_from_env() {
    let Ok(text) = std::env::var("ECON") else {
        return;
    };
    let patch: serde_json::Value = serde_json::from_str(&text).expect("ECON must be JSON");
    let mut base = serde_json::to_value(Econ::default()).expect("economy as JSON");
    if let (Some(b), Some(p)) = (base.as_object_mut(), patch.as_object()) {
        for (k, v) in p {
            match (b.get_mut(k), v) {
                (Some(serde_json::Value::Object(inner)), serde_json::Value::Object(over)) => {
                    for (ik, iv) in over {
                        inner.insert(ik.clone(), iv.clone());
                    }
                }
                _ => {
                    b.insert(k.clone(), v.clone());
                }
            }
        }
    }
    let econ: Econ =
        serde_json::from_value(base).expect("ECON fields must have the economy's types");
    if set_econ(econ).is_err() {
        panic!("the economy was read before ECON was applied");
    }
}

/// `HARM_BUDGET`: multiplies the Harmonist's search budget (the game's Harmonist III has 40,000).
fn budget_mult() -> f64 {
    std::env::var("HARM_BUDGET").map_or(1.0, |v| v.parse().expect("HARM_BUDGET"))
}

/// `CADENCE=NxM`: N sessions a day of M minutes each.
fn cadence_from_env() -> Option<(usize, f64)> {
    let v = std::env::var("CADENCE").ok()?;
    let (n, m) = v.split_once('x').expect("CADENCE must be like 4x20");
    let n: usize = n.parse().expect("CADENCE sessions a day");
    assert!(n >= 1, "CADENCE needs at least one session a day");
    Some((n, m.parse().expect("CADENCE minutes a session")))
}

/// Hours of a day spent awake: the sessions are spread evenly over them.
const AWAKE_SEC: f64 = 16.0 * 3600.0;

fn main() {
    econ_from_env();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let hours = args.first().map_or(30.0, |a| string_to_number(a));
    let verbose = args.iter().any(|a| a == "-v");
    let seconds = args.iter().any(|a| a == "--seconds");
    let dawn_after: Option<f64> = std::env::var("DAWN_AFTER")
        .ok()
        .map(|v| v.parse().expect("DAWN_AFTER must be seconds"));
    let cadence = cadence_from_env();
    let opening: f64 = std::env::var("OPENING")
        .ok()
        .map_or(0.0, |v| v.parse().expect("OPENING must be minutes"));
    let mut bot = Bot {
        s: new_game(
            std::env::var("SEED")
                .ok()
                .and_then(|x| x.parse().ok())
                .unwrap_or(12345.0),
        ),
        t: 0.0,
        ms: Vec::new(),
        en_cache: HashMap::new(),
        vigil_seen: HashMap::new(),
        bare_ever: f64::NEG_INFINITY,
        verbose,
    };
    let mut last_status = 0.0;
    let status_every = if cadence.is_some() { 86400.0 } else { 3600.0 };
    let mut endgame_set = false;
    let mut ablated_end = false;
    let mut since_shop = 0.0;
    let mut session_left = match cadence {
        Some((_, m)) => jsmath::max(m, opening) * 60.0,
        None => f64::INFINITY,
    };
    let mut session_no = 0usize;

    while bot.t < hours * 3600.0 && !bot.s.ended {
        if session_left <= 0.0 {
            // Away until the next session: the game's own catch-up, capped by the mainspring.
            let (n, m) = cadence.expect("sessions end only with a cadence");
            let between = AWAKE_SEC / n as f64;
            let slot = session_no % n;
            let to_next = if slot + 1 < n {
                between
            } else {
                86400.0 - (n as f64 - 1.0) * between
            };
            // `AWAY=K:H`: every K days, stay away H hours longer overnight.
            let away = std::env::var("AWAY").ok().map_or(0.0, |v| {
                let (k, h) = v.split_once(':').expect("AWAY must be like 7:48");
                let k: usize = k.parse().expect("AWAY days");
                if slot + 1 == n && (session_no / n + 1).is_multiple_of(k) {
                    h.parse::<f64>().expect("AWAY hours") * 3600.0
                } else {
                    0.0
                }
            });
            let gap = jsmath::max(60.0, to_next + away - m * 60.0);
            // Leaving: set the machine for its brightest chord, which is what the Age pays for.
            if !endgame_set
                && bot.s.vigil.as_deref() != Some("still")
                && std::env::var("LEAVE_INCOME").is_err()
            {
                for i in 0..bot.s.halls.len() {
                    if bot.s.halls[i].owned && bot.s.halls[i].spheres.iter().any(|x| x.owned) {
                        harmonize(
                            &mut bot.s,
                            i,
                            2500.0 * budget_mult(),
                            Goal::Bright,
                            300.0,
                            None,
                        );
                    }
                }
                engage(&mut bot.s);
            }
            let mut hook = auto_buy;
            catch_up(&mut bot.s, gap, Some(&mut hook));
            bot.s.events.clear();
            bot.note_bare();
            // Back at the machine: look the tuning over, as a player does.
            if bot.s.halls[0].spheres.iter().filter(|x| x.owned).count() > 1 && !endgame_set {
                Bot::retune(&mut bot.s, 2500.0);
            }
            bot.t += gap;
            session_no += 1;
            session_left = m * 60.0;
            bot.milestones();
            continue;
        }
        // With a comet due this session, tick finely so the Comet-catcher can time its Engage.
        let comet_near = comets_on(&bot.s)
            && bot.s.comet_at >= 0.0
            && bot.s.comet_at - bot.s.clock < session_left + 10.0
            && bot.s.comet_at + 10.0 > bot.s.clock;
        let dt = if comet_near {
            0.5
        } else {
            jsmath::min(30.0, jsmath::max(1.0, bot.s.night_time * 0.005))
        };
        if !bot.s.works.mainspring {
            // crank twice a second
            bot.s.lumen = bot.s.lumen + Decimal::from(2.0 * dt);
            bot.t += dt;
        } else {
            advance_time(&mut bot.s, dt, AdvanceOpts::default());
            bot.t += dt;
        }
        session_left -= dt;
        bot.s.events.clear();
        bot.note_bare();
        if comet_near {
            comet_catch(&mut bot.s);
        }
        since_shop += dt;
        if !endgame_set && (!comet_near || since_shop >= 30.0) {
            since_shop = 0.0;
            bot.shop();
            bot.still_hand();
        }
        bot.milestones();
        if !ablated_end
            && bot.s.halls.iter().all(|h| h.owned)
            && std::env::var("ABLATE").is_ok_and(|a| a.split(',').any(|x| x == "end"))
        {
            ablated_end = true;
            bot.probe_ablation();
        }
        if !endgame_set && bot.try_endgame() {
            endgame_set = true;
        }
        if endgame_set {
            continue;
        }
        // Dawn once the Night has run its full length and its Starlight lights the next star (or a
        // Vigil is waiting, or the one under way is over); with `DAWN_AFTER` (seconds), as soon as
        // it pays after that long instead, as the first playtesters did.
        if can_dawn(&bot.s) {
            let s = &bot.s;
            let g = dawn_gain(s);
            // A Precession that buys something comes before another Vigil.
            let vigil = if bot.buys_next() {
                None
            } else {
                bot.pick_vigil()
            };
            let ready = match dawn_after {
                Some(after) => g >= 1.0 && s.night_time >= after,
                None => {
                    s.night_time >= econ().starlight.full_night_sec
                        && match s.vigil.as_deref() {
                            // Leave a Vigil once no further rank is near, or after two hours.
                            Some(v) => {
                                s.night_time > 7200.0
                                    || (s.night_time >= 1800.0
                                        && vigil_next_goal(s, v)
                                            .is_none_or(|goal| s.vigil_best + 2.0 < goal))
                            }
                            None => {
                                vigil.is_some()
                                    || bot.next_node_cost().map_or_else(
                                        || {
                                            !banned("zenith")
                                                && zenith_blocker(s).is_none()
                                                && s.starlight + g >= zenith_cost(s)
                                        },
                                        |c| s.starlight + g >= c,
                                    )
                            }
                        }
                }
            };
            if ready {
                if bot.verbose {
                    println!(
                        "{} Dawn #{} night {} BC 1e{} +{} Starlight{}",
                        fmt_t(bot.t),
                        num(s.dawns + 1.0),
                        fmt_t(s.night_time),
                        js_to_fixed(s.brightest, 1),
                        num(g),
                        vigil
                            .map(|v| format!(" → Vigil {}", v.name))
                            .unwrap_or_default()
                    );
                }
                if let Some(left) = VIGILS.iter().find(|v| s.vigil.as_deref() == Some(v.id)) {
                    let seen = (s.vigil_best, bot.bare_ever);
                    if bot.verbose {
                        println!(
                            "{} Vigil {} reached 1e{}, rank {}",
                            fmt_t(bot.t),
                            left.name,
                            js_to_fixed(s.vigil_best, 1),
                            num(vigil_rank(s, left.id))
                        );
                    }
                    bot.vigil_seen.insert(left.id, seen);
                }
                match vigil {
                    Some(v) => {
                        start_vigil(&mut bot.s, v.id);
                    }
                    None => {
                        dawn(&mut bot.s, None);
                    }
                }
                bot.spend_starlight();
                if bot.s.halls[0].spheres.iter().filter(|x| x.owned).count() > 1 {
                    Bot::retune(&mut bot.s, 2500.0);
                }
            }
        }
        // Precess once the Age's Polestars buy the next Hall or Axiom.
        if bot.buys_next() {
            let g = polestar_gain(&bot.s);
            {
                if let Some(left) = VIGILS.iter().find(|v| bot.s.vigil.as_deref() == Some(v.id)) {
                    // A Vigil cut short says nothing about what it can reach.
                    if bot.s.night_time >= 1800.0 && bot.s.vigil_best.is_finite() {
                        let seen = (bot.s.vigil_best, bot.bare_ever);
                        bot.vigil_seen.insert(left.id, seen);
                    }
                }
                if bot.verbose {
                    println!(
                        "{} PRECESSION #{} +{} Polestars (age {}, BC 1e{}, zenith {}, comets {})",
                        fmt_t(bot.t),
                        num(bot.s.precessions + 1.0),
                        num(g),
                        fmt_t(bot.s.age_time),
                        js_to_fixed(bot.s.brightest_age, 1),
                        num(bot.s.zenith),
                        num(bot.s.stats.comets)
                    );
                }
                if std::env::var("VIGIL_PROBE").is_ok() {
                    bot.probe_vigils();
                }
                if std::env::var("ABLATE").is_ok_and(|a| a.split(',').any(|x| x == num(bot.s.age)))
                {
                    bot.probe_ablation();
                }
                precess(&mut bot.s);
                bot.spend_polestars();
                bot.spend_starlight();
                Bot::retune(&mut bot.s, 2500.0);
            }
        }
        if bot.t - last_status > status_every {
            last_status = bot.t;
            let s = &bot.s;
            println!(
                "{} night {} ({}) lumen {} rate 1e{}/s tempo {} BC 1e{} age BC 1e{} ★{}/{} ✦{}/{} depth {}/{} lim {} primes {} halls {} spheres {} nodes {} vigils {}",
                fmt_t(bot.t),
                num(s.night),
                fmt_t(s.night_time),
                s.lumen.to_exponential(2),
                js_to_fixed(rate_log(s), 1),
                js_to_fixed(tempo(s), 1),
                js_to_fixed(s.brightest, 1),
                js_to_fixed(s.brightest_age, 1),
                num(s.starlight),
                num(s.starlight_total),
                num(s.polestars),
                num(s.polestars_total),
                num(s.works.depth),
                num(depth_cap(s)),
                num(limit(s)),
                primes_unlocked(s)
                    .iter()
                    .map(|&p| num(p))
                    .collect::<String>(),
                s.halls.iter().filter(|h| h.owned).count(),
                s.halls
                    .iter()
                    .map(|h| h.spheres.iter().filter(|x| x.mounted).count().to_string())
                    .collect::<Vec<_>>()
                    .join("/"),
                s.nodes.len(),
                VIGILS
                    .iter()
                    .map(|v| num(vigil_rank(s, v.id)))
                    .collect::<String>()
            );
        }
    }
    println!("\n--- milestones (calendar time)");
    for (n, t) in &bot.ms {
        println!("{:>8}  {}  {n}", fmt_t(*t), days(*t));
    }
    println!(
        "ended: {}  night BC 1e{} age BC 1e{}  vigil ranks {}  dawns {}  precessions {}  total {} ({})  played {}",
        bot.s.ended,
        js_to_fixed(bot.s.brightest, 1),
        js_to_fixed(bot.s.brightest_age, 1),
        VIGILS
            .iter()
            .map(|v| num(vigil_rank(&bot.s, v.id)))
            .collect::<String>(),
        num(bot.s.dawns),
        num(bot.s.precessions),
        fmt_t(bot.t),
        days(bot.t),
        fmt_t(bot.s.stats.play_seconds)
    );
    if seconds {
        println!("\n--- milestone seconds");
        for (n, t) in &bot.ms {
            println!("{:>12}  {n}", num(*t));
        }
        println!("{:>12}  total", num(bot.t));
    }
    if let Ok(path) = std::env::var("SNAPSHOT") {
        bot.s.saved_at = 0.0;
        std::fs::write(&path, export_string(&bot.s)).expect("write snapshot");
        println!("snapshot written to {path}");
    }
}
