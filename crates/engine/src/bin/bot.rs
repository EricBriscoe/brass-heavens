//! Balance bot (a port of `sim/bot.ts`, last at de95a17): plays the real engine with a greedy buyer, the Harmonist, and simple
//! prestige rules, then prints when each pacing milestone of spec 6.1 happened.
//!
//! Run: `cargo run -p brass-engine --release --bin bot [-- hours] [-v] [--seconds]`
//! (the workspace release profile optimizes for size, for the wasm game; with
//! `CARGO_PROFILE_RELEASE_OPT_LEVEL=3` the 10-hour game runs about twice as fast).
//! As in TypeScript, the first argument is the hours: `-v` alone means NaN hours.
//! Environment: `ECON` (JSON patch of the economy, one level deep), `DAWN_AFTER` (seconds: Dawn
//! as soon as it pays after that long, instead of at peak Starlight per hour), `SNAPSHOT` (file for the final
//! export string). The output matches the TypeScript bot line for line; `--seconds` adds the exact
//! bot time of each milestone.

// As in the engine: `!(x > 0)` keeps JavaScript's NaN handling, and index loops mirror the TS.
#![allow(clippy::neg_cmp_op_on_partial_ord, clippy::needless_range_loop)]

use brass_engine::actions::{buy, engage};
use brass_engine::advance::{AdvanceOpts, advance_time};
use brass_engine::cache::invalidate;
use brass_engine::content::economy::{Econ, set_econ};
use brass_engine::content::vigils::VIGILS;
use brass_engine::decimal::{Decimal, js_number_to_string, js_to_fixed};
use brass_engine::derived::{
    BuyItem, blocker, cost_of, depth_cap, has, limit, primes_unlocked, tempo,
};
use brass_engine::harmonist::{Goal, apply_periods, harmonize};
use brass_engine::jsmath::{self, log10, pow, string_to_number};
use brass_engine::live::live;
use brass_engine::math::log_add;
use brass_engine::prestige::{
    buy_axiom, buy_hall, buy_node, can_dawn, can_precess, dawn, dawn_gain, node_blocker, node_cost,
    polestar_gain, precess, start_vigil,
};
use brass_engine::save::{deserialize, export_string, serialize};
use brass_engine::state::{GameState, new_game};
use brass_engine::tuning::avg_per_beat;
use std::collections::HashMap;

fn fmt_t(t: f64) -> String {
    format!(
        "{}h{:0>2}m",
        js_number_to_string((t / 3600.0).floor()),
        js_number_to_string(((t % 3600.0) / 60.0).floor())
    )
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

const PS_ORDER: [Ps; 11] = [
    Ps::Hall(1),
    Ps::Axiom("p11"),
    Ps::Axiom("memory"),
    Ps::Axiom("lim12"),
    Ps::Axiom("sympathy"),
    Ps::Axiom("perpetual"),
    Ps::Axiom("p13"),
    Ps::Hall(2),
    Ps::Axiom("cartography"),
    Ps::Axiom("lim16"),
    Ps::Hall(3),
];

struct Bot {
    s: GameState,
    t: f64,
    ms: Vec<(&'static str, f64)>,
    en_cache: HashMap<(BuyItem, u64), (f64, f64)>,
    verbose: bool,
}

impl Bot {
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
        engage(s);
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
        let want = [10, 8, 1, 1];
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
                    && node_blocker(s, id).is_none()
                    && s.starlight >= node_cost(s, id)
                {
                    buy_node(s, id);
                    again = true;
                    break;
                }
            }
        }
    }

    fn spend_polestars(&mut self) {
        let s = &mut self.s;
        for x in &PS_ORDER {
            match *x {
                Ps::Hall(h) => {
                    if !s.halls[h].owned && !buy_hall(s, h) {
                        return;
                    }
                }
                Ps::Axiom(id) => {
                    if !s.axioms.truthy(id) && !buy_axiom(s, id) {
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
        if s.halls.iter().filter(|h| h.owned).count() >= 3 {
            hit.push("third Hall");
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
        apply_periods(
            s,
            0,
            &b[b.len() - 8..],
            &[2.0, 4.0, 6.0, 8.0, 10.0, 12.0, 14.0, 16.0],
        );
        apply_periods(
            s,
            1,
            &g[g.len() - 8..],
            &[1.0, 3.0, 5.0, 7.0, 9.0, 11.0, 13.0, 15.0],
        );
        apply_periods(s, 2, &j[j.len() - 1..], &[1.0]);
        apply_periods(s, 3, &go[go.len() - 1..], &[1.0]);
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

fn main() {
    econ_from_env();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let hours = args.first().map_or(30.0, |a| string_to_number(a));
    let verbose = args.iter().any(|a| a == "-v");
    let seconds = args.iter().any(|a| a == "--seconds");
    let dawn_after: Option<f64> = std::env::var("DAWN_AFTER")
        .ok()
        .map(|v| v.parse().expect("DAWN_AFTER must be seconds"));
    let mut bot = Bot {
        s: new_game(12345.0),
        t: 0.0,
        ms: Vec::new(),
        en_cache: HashMap::new(),
        verbose,
    };
    let (mut night_best, mut age_start, mut age_best, mut last_status) = (0.0, 0.0, 0.0, 0.0);
    let mut vigil_idx = 0;
    let mut endgame_set = false;

    while bot.t < hours * 3600.0 && !bot.s.ended {
        let dt = jsmath::min(30.0, jsmath::max(1.0, bot.s.night_time * 0.005));
        if !bot.s.works.mainspring {
            // crank twice a second
            bot.s.lumen = bot.s.lumen + Decimal::from(2.0 * dt);
            bot.t += dt;
        } else {
            advance_time(&mut bot.s, dt, AdvanceOpts::default());
            bot.t += dt;
        }
        if !endgame_set {
            bot.shop();
        }
        bot.milestones();
        if !endgame_set && bot.try_endgame() {
            endgame_set = true;
        }
        if endgame_set {
            continue;
        }
        // Dawn when Starlight per hour of Night has peaked; with `DAWN_AFTER` (seconds), Dawn as soon
        // as it pays after that long instead, as playtesters did (Nights of a few minutes).
        if can_dawn(&bot.s) {
            let s = &bot.s;
            let g = dawn_gain(s);
            let r = g / jsmath::max(1.0, s.night_time);
            night_best = jsmath::max(night_best, r);
            let ready = match dawn_after {
                Some(after) => g >= 1.0 && s.night_time >= after,
                None => g >= 1.0 && r < 0.85 * night_best && s.night_time > 900.0,
            };
            if ready || s.night_time > 6.0 * 3600.0 {
                let vigil = if has(s, "a.vigil") {
                    VIGILS[vigil_idx.min(VIGILS.len())..]
                        .iter()
                        .find(|v| !s.vigils_done.truthy(v.id) && v.goal <= s.brightest - 1.0)
                } else {
                    None
                };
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
                match vigil {
                    Some(v) => {
                        start_vigil(&mut bot.s, v.id);
                        vigil_idx = VIGILS.iter().position(|x| x.id == v.id).expect("a vigil") + 1;
                    }
                    None => {
                        dawn(&mut bot.s, None);
                    }
                }
                night_best = 0.0;
                bot.spend_starlight();
                if bot.s.halls[0].spheres.iter().filter(|x| x.owned).count() > 1 {
                    Bot::retune(&mut bot.s, 2500.0);
                }
            }
        }
        if can_precess(&bot.s) {
            let g = polestar_gain(&bot.s);
            let r = g / jsmath::max(1.0, bot.t - age_start);
            age_best = jsmath::max(age_best, r);
            if r < 0.85 * age_best && bot.t - age_start > 3600.0 {
                if bot.verbose {
                    println!(
                        "{} PRECESSION #{} +{} Polestars (age {}, BC 1e{})",
                        fmt_t(bot.t),
                        num(bot.s.precessions + 1.0),
                        num(g),
                        fmt_t(bot.t - age_start),
                        js_to_fixed(bot.s.brightest_age, 1)
                    );
                }
                precess(&mut bot.s);
                age_start = bot.t;
                age_best = 0.0;
                vigil_idx = 0;
                bot.spend_polestars();
                bot.spend_starlight();
                Bot::retune(&mut bot.s, 2500.0);
            }
        }
        if bot.t - last_status > 3600.0 {
            last_status = bot.t;
            let s = &bot.s;
            println!(
                "{} night {} ({}) lumen {} rate 1e{}/s tempo {} BC 1e{} ★{}/{} ✦{}/{} depth {}/{} lim {} primes {} halls {} spheres {} nodes {} vigils {}",
                fmt_t(bot.t),
                num(s.night),
                fmt_t(s.night_time),
                s.lumen.to_exponential(2),
                js_to_fixed(rate_log(s), 1),
                js_to_fixed(tempo(s), 1),
                js_to_fixed(s.brightest, 1),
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
                s.vigils_done.len()
            );
        }
    }
    println!("\n--- milestones (bot time; a person is ~2x slower)");
    for (n, t) in &bot.ms {
        println!("{:>7}  {n}", fmt_t(*t));
    }
    println!(
        "ended: {}  dawns {}  precessions {}  total {}",
        bot.s.ended,
        num(bot.s.dawns),
        num(bot.s.precessions),
        fmt_t(bot.t)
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
