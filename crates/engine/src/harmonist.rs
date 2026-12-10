//! The Harmonist: a deterministic local search over tunings (`src/engine/harmonist.ts`).

use crate::actions::{engage, set_draft_period};
use crate::content::economy::econ;
use crate::content::halls::HALLS;
use crate::derived::{
    has, limit, log_g, log_mass, mounts_allowed, period, periods_from, periods_list, primes_for,
    primes_unlocked, strength, tempo,
};
use crate::js::{Json, json_string};
use crate::jsmath::{self, log10, pow, to_int32};
use crate::math::{gcd, lcm_safe, mulberry32};
use crate::resonance::{all_res, ratio_ab, ratio_key, res_by_ab};
use crate::state::{GameState, HarmonistGoal};
use crate::tuning::{high_bit, res_log};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;

/// What the search optimizes: `'income' | 'bright' | { insight: key }`.
#[derive(Clone, Debug, PartialEq)]
pub enum Goal {
    Income,
    Bright,
    Insight(String),
}

impl From<HarmonistGoal> for Goal {
    fn from(g: HarmonistGoal) -> Self {
        match g {
            HarmonistGoal::Income => Goal::Income,
            HarmonistGoal::Bright => Goal::Bright,
        }
    }
}

impl Serialize for Goal {
    fn serialize<S: Serializer>(&self, ser: S) -> Result<S::Ok, S::Error> {
        match self {
            Goal::Income => ser.serialize_str("income"),
            Goal::Bright => ser.serialize_str("bright"),
            Goal::Insight(k) => {
                let mut m = BTreeMap::new();
                m.insert("insight", k);
                m.serialize(ser)
            }
        }
    }
}

impl<'de> Deserialize<'de> for Goal {
    fn deserialize<D: Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Name(String),
            Insight { insight: String },
        }
        match Raw::deserialize(de)? {
            Raw::Name(n) if n == "income" => Ok(Goal::Income),
            Raw::Name(n) if n == "bright" => Ok(Goal::Bright),
            Raw::Name(n) => Err(serde::de::Error::custom(format!("unknown goal {n}"))),
            Raw::Insight { insight } => Ok(Goal::Insight(insight)),
        }
    }
}

/// Everything the search needs; plain data so it can cross to a Web Worker.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchInput {
    pub candidates: Vec<f64>,
    pub log_masses: Vec<f64>,
    pub strengths: BTreeMap<String, f64>,
    pub limit: f64,
    pub log_g: f64,
    #[serde(default)]
    pub jet_only: bool,
    #[serde(default)]
    pub overtones: bool,
    pub goal: Goal,
    /// Largest allowed Grand Conjunction interval, in beats.
    pub max_cycle: f64,
    #[serde(default)]
    pub coprime: bool,
    /// Periods mounted in the other Halls' drafts: the brightest-chord goal also counts the
    /// resonances this Hall would sound against them in a Syzygy.
    #[serde(default)]
    pub other_periods: Vec<f64>,
    /// Real sphere index for each entry of logMasses.
    #[serde(default)]
    pub sphere_idx: Option<Vec<usize>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EvalResult {
    pub avg: f64,
    pub full: f64,
    pub full_l: f64,
}

const MAXN: usize = 10;
const SIZE: usize = 1 << MAXN;

/// The scratch buffers and per-input tables of one search (the TypeScript module-level arrays).
struct Evaluator {
    st: [f64; 80],
    log_res: [f64; 80],
    f: Vec<f64>,
    l: Vec<f64>,
    sum: Vec<f64>,
    lm: Vec<f64>,
    bits: Vec<u32>,
    cnt: Vec<u8>,
    pair: Vec<i32>,
}

impl Evaluator {
    fn new(inp: &SearchInput) -> Self {
        let mut st = [0f64; 80];
        let mut log_res = [0f64; 80];
        for r in all_res() {
            st[r.index] = inp.strengths.get(&r.key).copied().unwrap_or(0.0);
            log_res[r.index] = log10(1.0 + st[r.index]);
        }
        Evaluator {
            st,
            log_res,
            f: vec![0.0; SIZE],
            l: vec![0.0; SIZE],
            sum: vec![0.0; SIZE],
            lm: vec![0.0; SIZE],
            bits: vec![0; SIZE * 3],
            cnt: vec![0; SIZE * 80],
            pair: vec![-1; MAXN * MAXN],
        }
    }

    /// Fast allocation-free evaluation of a tuning (average income and Grand Conjunction, log10).
    fn eval(&mut self, inp: &SearchInput, ps: &[f64], masses: &[f64]) -> EvalResult {
        let n = ps.len();
        if n == 0 {
            return EvalResult {
                avg: f64::NEG_INFINITY,
                full: f64::NEG_INFINITY,
                full_l: f64::INFINITY,
            };
        }
        let size = 1usize << n;
        let mut r#ref = f64::NEG_INFINITY;
        let mut rel = [0f64; MAXN];
        for i in 0..n {
            r#ref = jsmath::max(r#ref, masses[i] + log10(ps[i]));
        }
        for i in 0..n {
            rel[i] = pow(10.0, masses[i] + log10(ps[i]) - r#ref);
        }
        let ot = inp.overtones;
        for i in 0..n {
            for j in 0..i {
                let mut idx = -1;
                if let Some((a, b)) = ratio_ab(ps[i], ps[j])
                    && a <= inp.limit
                    && let Some(def) = res_by_ab(a, b)
                {
                    idx = def.index as i32;
                }
                self.pair[i * n + j] = idx;
                self.pair[j * n + i] = idx;
            }
        }
        self.l[0] = 1.0;
        self.sum[0] = 0.0;
        self.lm[0] = 0.0;
        self.bits[0] = 0;
        self.bits[1] = 0;
        self.bits[2] = 0;
        if ot {
            self.cnt[..80].fill(0);
        }
        for s in 1..size {
            let h = high_bit(s);
            let p = s ^ (1 << h);
            self.l[s] = lcm_safe(self.l[p], ps[h]);
            self.sum[s] = self.sum[p] + rel[h];
            self.bits[s * 3] = self.bits[p * 3];
            self.bits[s * 3 + 1] = self.bits[p * 3 + 1];
            self.bits[s * 3 + 2] = self.bits[p * 3 + 2];
            if ot {
                self.cnt.copy_within(p * 80..p * 80 + 80, s * 80);
            }
            let mut lm = self.lm[p];
            for j in 0..h {
                if p & (1 << j) == 0 {
                    continue;
                }
                let idx = self.pair[h * n + j];
                if idx < 0 {
                    continue;
                }
                let idx = idx as usize;
                let w = s * 3 + (idx >> 5);
                let b = 1u32 << (idx & 31);
                if self.bits[w] & b == 0 {
                    self.bits[w] |= b;
                    lm += self.log_res[idx];
                } else if ot {
                    let c = self.cnt[s * 80 + idx] as f64;
                    lm += res_log(self.st[idx], c + 1.0, true) - res_log(self.st[idx], c, true);
                }
                if ot {
                    self.cnt[s * 80 + idx] = self.cnt[s * 80 + idx].wrapping_add(1);
                }
            }
            self.lm[s] = lm;
            self.f[s] = if inp.jet_only && s != size - 1 {
                0.0
            } else {
                self.sum[s] * pow(10.0, lm)
            };
        }
        let f_full = self.f[size - 1];
        let full_l = self.l[size - 1];
        self.f[0] = 0.0;
        for i in 0..n {
            let bit = 1 << i;
            for s in 0..size {
                if s & bit != 0 {
                    self.f[s] -= self.f[s ^ bit];
                }
            }
        }
        let mut avg = 0.0;
        for t in 1..size {
            if self.l[t] != f64::INFINITY {
                avg += self.f[t] / self.l[t];
            }
        }
        let base = inp.log_g + r#ref;
        EvalResult {
            avg: if avg > 0.0 {
                base + log10(avg)
            } else {
                f64::NEG_INFINITY
            },
            full: base + log10(f_full),
            full_l,
        }
    }
}

impl Evaluator {
    /// log10 of what the resonances between this tuning and the other Halls' periods would add
    /// to a Syzygy, counting each resonance once and only if the tuning does not hold it itself.
    /// Reads the pairs the last `eval` of `ps` left.
    fn cross(&self, inp: &SearchInput, ps: &[f64]) -> f64 {
        if inp.other_periods.is_empty() {
            return 0.0;
        }
        let n = ps.len();
        let mut seen = [false; 80];
        for i in 0..n {
            for j in 0..i {
                let idx = self.pair[i * n + j];
                if idx >= 0 {
                    seen[idx as usize] = true;
                }
            }
        }
        let mut add = 0.0;
        for &p in ps {
            for &q in &inp.other_periods {
                if let Some((a, b)) = ratio_ab(p, q)
                    && a <= inp.limit
                    && let Some(def) = res_by_ab(a, b)
                    && !seen[def.index]
                {
                    seen[def.index] = true;
                    add += self.log_res[def.index];
                }
            }
        }
        add
    }
}

/// `evalTuning(inp, ps, masses = inp.logMasses)`.
pub fn eval_tuning(inp: &SearchInput, ps: &[f64], masses: Option<&[f64]>) -> EvalResult {
    Evaluator::new(inp).eval(inp, ps, masses.unwrap_or(&inp.log_masses))
}

fn pairs_holding(ps: &[f64], key: &str) -> f64 {
    let mut c = 0.0;
    for i in 0..ps.len() {
        for j in 0..i {
            if ratio_key(ps[i], ps[j]).is_some_and(|r| r.key == key) {
                c += 1.0;
            }
        }
    }
    c
}

fn score(ev: &mut Evaluator, inp: &SearchInput, max_cycle: f64, ps: &[f64], masses: &[f64]) -> f64 {
    if inp.coprime {
        for i in 0..ps.len() {
            for j in 0..i {
                if gcd(ps[i], ps[j]) > 1.0 {
                    return f64::NEG_INFINITY;
                }
            }
        }
    }
    let e = ev.eval(inp, ps, masses);
    if !(e.full_l <= max_cycle) {
        return f64::NEG_INFINITY;
    }
    match &inp.goal {
        Goal::Income => e.avg - 1e-7 * log10(e.full_l),
        Goal::Bright => e.full + ev.cross(inp, ps),
        Goal::Insight(k) => pairs_holding(ps, k) * 1e4 + e.avg,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SearchResult {
    pub periods: Vec<f64>,
    pub score: f64,
    pub evals: f64,
}

/// A stable sort with a JavaScript comparator (negative: a first).
fn js_sort<T: Copy>(xs: &mut [T], cmp: impl Fn(T, T) -> f64) {
    xs.sort_by(|&a, &b| {
        let c = cmp(a, b);
        if c < 0.0 {
            std::cmp::Ordering::Less
        } else if c > 0.0 {
            std::cmp::Ordering::Greater
        } else {
            std::cmp::Ordering::Equal
        }
    });
}

fn sorted(a: &[f64]) -> Vec<f64> {
    let mut v = a.to_vec();
    js_sort(&mut v, |x, y| x - y);
    v
}

fn rand_index(rng: &mut dyn FnMut() -> f64, len: usize) -> usize {
    (rng() * len as f64).floor() as usize
}

/// Iterated local search over period sets. Periods are assigned ascending to spheres in ascending
/// mass (heavy spheres on long periods, the pattern the design sims found), then a final pass tries
/// swaps. Deterministic for a given rng.
pub fn search_tuning(inp: &SearchInput, budget: f64, rng: &mut dyn FnMut() -> f64) -> SearchResult {
    let n = inp.log_masses.len();
    let c: Vec<f64> = inp
        .candidates
        .iter()
        .copied()
        .filter(|&p| p <= inp.max_cycle)
        .collect();
    if c.len() < n || n == 0 {
        return SearchResult {
            periods: c[..n.min(c.len())].to_vec(),
            score: f64::NEG_INFINITY,
            evals: 0.0,
        };
    }
    let mut ev = Evaluator::new(inp);
    let mut order: Vec<usize> = (0..n).collect();
    js_sort(&mut order, |a, b| inp.log_masses[a] - inp.log_masses[b]);
    let ms: Vec<f64> = order.iter().map(|&i| inp.log_masses[i]).collect();
    let mut evals = 0.0;
    let mc = inp.max_cycle;
    let val = |ev: &mut Evaluator, evals: &mut f64, set: &[f64]| {
        *evals += 1.0;
        score(ev, inp, mc, set, &ms)
    };

    // Greedy start: grow the set one period at a time using the lightest spheres' masses.
    let mut cur: Vec<f64> = Vec::new();
    let per_step = jsmath::max(8.0, ((budget * 0.3) / n as f64).floor());
    let half = (jsmath::to_int32(per_step) >> 1) as usize;
    for _ in 0..n {
        let mut best = f64::NEG_INFINITY;
        let mut best_set: Option<Vec<f64>> = None;
        let pool: Vec<f64> = if c.len() as f64 <= per_step {
            c.clone()
        } else {
            let mut all: Vec<f64> = c[..half.min(c.len())].to_vec();
            for _ in 0..half {
                all.push(c[rand_index(rng, c.len())]);
            }
            let mut uniq: Vec<f64> = Vec::new();
            for p in all {
                if !uniq.contains(&p) {
                    uniq.push(p);
                }
            }
            uniq
        };
        for &p in &pool {
            if cur.contains(&p) {
                continue;
            }
            let mut set = cur.clone();
            set.push(p);
            let set = sorted(&set);
            evals += 1.0;
            let v = score(&mut ev, inp, f64::INFINITY, &set, &ms[n - set.len()..]);
            if v > best {
                best = v;
                best_set = Some(set);
            }
        }
        cur = match best_set {
            Some(set) => set,
            None => {
                let p = *c
                    .iter()
                    .find(|p| !cur.contains(p))
                    .expect("enough candidates");
                let mut set = cur.clone();
                set.push(p);
                sorted(&set)
            }
        };
    }
    let mut cur_v = val(&mut ev, &mut evals, &cur);
    if cur_v == f64::NEG_INFINITY {
        cur = c[..n].to_vec();
        cur_v = val(&mut ev, &mut evals, &cur);
    }
    let mut best = cur.clone();
    let mut best_v = cur_v;
    let primes: Vec<f64> = [2.0, 3.0, 5.0, 7.0, 11.0, 13.0]
        .into_iter()
        .filter(|&q| c.iter().any(|&p| p % q == 0.0))
        .collect();

    let climb = |ev: &mut Evaluator,
                 evals: &mut f64,
                 rng: &mut dyn FnMut() -> f64,
                 cur: &mut Vec<f64>,
                 cur_v: &mut f64,
                 best: &mut Vec<f64>,
                 best_v: &mut f64| {
        let mut improved = true;
        while improved && *evals < budget {
            improved = false;
            let mut moves: Vec<(usize, f64)> = Vec::new();
            for i in 0..n {
                for &p in &c {
                    if !cur.contains(&p) {
                        moves.push((i, p));
                    }
                }
            }
            for k in (1..moves.len()).rev() {
                let j = rand_index(rng, k + 1);
                moves.swap(k, j);
            }
            for &(i, p) in &moves {
                if *evals >= budget {
                    break;
                }
                let mut next = cur.clone();
                next[i] = p;
                let set = sorted(&next);
                *evals += 1.0;
                let v = score(ev, inp, mc, &set, &ms);
                if v > *cur_v {
                    *cur = set;
                    *cur_v = v;
                    improved = true;
                    break;
                }
            }
            if !improved && inp.goal == Goal::Bright && *evals < budget {
                for &q in &primes {
                    let set: Vec<f64> = cur.iter().map(|&p| p * q).collect();
                    if set.iter().any(|p| !c.contains(p)) {
                        continue;
                    }
                    *evals += 1.0;
                    let v = score(ev, inp, mc, &set, &ms);
                    if v > *cur_v {
                        *cur = set;
                        *cur_v = v;
                        improved = true;
                        break;
                    }
                }
            }
        }
        if *cur_v > *best_v {
            *best = cur.clone();
            *best_v = *cur_v;
        }
    };

    climb(
        &mut ev,
        &mut evals,
        rng,
        &mut cur,
        &mut cur_v,
        &mut best,
        &mut best_v,
    );
    while evals < budget {
        cur = best.clone();
        let kicks = 1 + (rng() * jsmath::min(3.0, n as f64)).floor() as usize;
        for _ in 0..kicks {
            let p = c[rand_index(rng, c.len())];
            if !cur.contains(&p) {
                let at = rand_index(rng, n);
                cur[at] = p;
            }
        }
        cur = sorted(&cur);
        let mut uniq = cur.clone();
        uniq.dedup();
        if uniq.len() != n {
            continue;
        }
        cur_v = val(&mut ev, &mut evals, &cur);
        climb(
            &mut ev,
            &mut evals,
            rng,
            &mut cur,
            &mut cur_v,
            &mut best,
            &mut best_v,
        );
    }

    // Map back to sphere order, then polish with swaps.
    let mut periods = vec![0.0; n];
    for (k, &sphere) in order.iter().enumerate() {
        periods[sphere] = best[k];
    }
    let mut pv = score(&mut ev, inp, mc, &periods, &inp.log_masses);
    for i in 0..n {
        for j in 0..i {
            let mut next = periods.clone();
            next.swap(i, j);
            let v = score(&mut ev, inp, mc, &next, &inp.log_masses);
            evals += 1.0;
            if v > pv {
                pv = v;
                periods[i] = next[i];
                periods[j] = next[j];
            }
        }
    }
    SearchResult {
        periods,
        score: pv,
        evals,
    }
}

/// Build the search input for a Hall from the game state.
pub fn build_search_input(
    s: &GameState,
    hall: usize,
    goal: Goal,
    max_cycle_sec: f64,
) -> SearchInput {
    let sp = &s.halls[hall].spheres;
    let mut idx: Vec<usize> = (0..sp.len()).filter(|&i| sp[i].owned).collect();
    let mut cap = mounts_allowed(s, hall);
    let vigil = s.vigil.as_deref();
    if vigil == Some("strangers") {
        cap = cap.min(primes_for(s, hall).len() + 1);
    }
    if idx.len() > cap {
        js_sort(&mut idx, |a, b| log_mass(s, hall, b) - log_mass(s, hall, a));
        idx.truncate(cap);
        js_sort(&mut idx, |a, b| a as f64 - b as f64);
    }
    let mut cands = periods_list(s, hall);
    if vigil == Some("long") {
        cands.retain(|&p| p >= 30.0);
    }
    if vigil == Some("silence") {
        cands.retain(|&p| p % 2.0 == 1.0);
    }
    let t = tempo(s);
    let mut other_periods = Vec::new();
    if econ().harmonist_cross {
        for (hi, h) in s.halls.iter().enumerate() {
            if hi != hall && h.owned {
                for x in h.spheres.iter().filter(|x| x.owned && x.draft_mounted) {
                    let p = period(&x.draft_gears);
                    if !other_periods.contains(&p) {
                        other_periods.push(p);
                    }
                }
            }
        }
    }
    let strengths = all_res()
        .iter()
        .map(|r| (r.key.clone(), strength(s, &r.key, Some(hall))))
        .collect();
    SearchInput {
        candidates: cands,
        log_masses: idx.iter().map(|&i| log_mass(s, hall, i)).collect(),
        strengths,
        limit: limit(s),
        log_g: log_g(s, hall),
        jet_only: HALLS[hall].jet_only,
        overtones: has(s, "l.overtones"),
        goal,
        max_cycle: if t > 0.0 {
            jsmath::max(12.0, t * max_cycle_sec)
        } else {
            1e4
        },
        coprime: vigil == Some("strangers"),
        other_periods,
        sphere_idx: Some(idx),
    }
}

/// Write a search result into the Hall's draft.
pub fn apply_periods(s: &mut GameState, hall: usize, sphere_idx: &[usize], periods: &[f64]) {
    for (i, x) in s.halls[hall].spheres.iter_mut().enumerate() {
        if x.owned {
            x.draft_mounted = sphere_idx.contains(&i);
        }
    }
    for (k, &i) in sphere_idx.iter().enumerate() {
        if let Some(&p) = periods.get(k) {
            set_draft_period(s, hall, i, p);
        }
    }
}

/// `harmonize(s, hall, budget, goal, maxCycleSec, rng)`; `rng: None` is the TypeScript default,
/// `mulberry32(s.seed ^ s.night)`.
pub fn harmonize(
    s: &mut GameState,
    hall: usize,
    budget: f64,
    goal: Goal,
    max_cycle_sec: f64,
    rng: Option<&mut dyn FnMut() -> f64>,
) -> SearchResult {
    let inp = build_search_input(s, hall, goal, max_cycle_sec);
    let mut default = mulberry32((to_int32(s.seed) ^ to_int32(s.night)) as f64);
    let mut next = || default.next();
    let rng: &mut dyn FnMut() -> f64 = match rng {
        Some(r) => r,
        None => &mut next,
    };
    // Deep trains offer many more periods than the search can cover: also search the periods a
    // train of four builds, and keep the better tuning, so a deeper train never tunes worse.
    let r = if econ().harmonist_shallow && s.works.depth > 4.0 {
        let shallow = periods_from(&primes_for(s, hall), 4.0);
        let mut low = inp.clone();
        low.candidates.retain(|p| shallow.contains(p));
        let a = search_tuning(&low, budget / 2.0, rng);
        let b = search_tuning(&inp, budget / 2.0, rng);
        if a.score >= b.score { a } else { b }
    } else {
        search_tuning(&inp, budget, rng)
    };
    if r.periods.len() == inp.log_masses.len() && r.score > f64::NEG_INFINITY {
        let idx = inp.sphere_idx.clone().unwrap_or_default();
        apply_periods(s, hall, &idx, &r.periods);
    }
    r
}

/// Changes whenever the Harmonist's answer could change (spheres, depth, gears, limit, rules).
pub fn tuning_signature(s: &GameState) -> String {
    let halls = s
        .halls
        .iter()
        .map(|h| {
            Json::Num(if h.owned {
                h.spheres.iter().filter(|x| x.owned).count() as f64
            } else {
                -1.0
            })
        })
        .collect();
    json_string(&Json::Arr(vec![
        Json::Arr(halls),
        Json::Num(s.works.depth),
        Json::Arr(primes_unlocked(s).into_iter().map(Json::Num).collect()),
        Json::Num(limit(s)),
        s.vigil.clone().map_or(Json::Null, Json::Str),
    ]))
}

/// The tuning a Head Start Night begins with (the hook `harmonist.ts` gives `setNightTuner`).
pub fn night_tuner(s: &mut GameState, hall: usize) {
    let mut r = mulberry32((to_int32(s.seed) ^ to_int32(s.night * 7919.0)) as f64);
    harmonize(s, hall, 400.0, Goal::Income, 600.0, Some(&mut || r.next()));
    engage(s);
}
