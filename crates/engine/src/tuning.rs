//! Closed-form payouts of one orrery (`src/engine/tuning.ts`).

use crate::jsmath::{self, log10, pow};
use crate::math::{lcm_safe, multiples_in, popcount};
use crate::resonance::{ratio_ab, ratio_key, res_by_ab};

pub struct OrreryInput<'a> {
    pub periods: Vec<f64>,
    /// log10 of each sphere's mass (all multipliers except G).
    pub log_masses: Vec<f64>,
    /// Strength of a resonance by key.
    pub strength: &'a dyn Fn(&str) -> f64,
    pub limit: f64,
    /// log10 of the global multiplier G.
    pub log_g: f64,
    /// Only the grand conjunction pays (Hall of Jet).
    pub jet_only: bool,
    /// Multiplier on conjunctions inside a comet window (`undefined` → None → 1).
    pub comet_mult: Option<f64>,
    /// Overtones: each repeat of a resonance in one chord adds 10% of its strength, up to +100%.
    pub overtones: bool,
}

/// log10 of a resonance's factor when c pairs in the chord hold it.
pub(crate) fn res_log(st: f64, c: f64, overtones: bool) -> f64 {
    log10(
        1.0 + st
            * (if overtones {
                1.0 + 0.1 * jsmath::min(10.0, c - 1.0)
            } else {
                1.0
            }),
    )
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResonantPair {
    pub i: usize,
    pub j: usize,
    pub key: &'static str,
    pub lcm: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Compiled {
    pub n: usize,
    pub periods: Vec<f64>,
    /// log10 scale: f(S) = fRel(S) * 10^K.
    pub k: f64,
    pub log_f: Vec<f64>,
    pub f_rel: Vec<f64>,
    pub g_rel: Vec<f64>,
    pub g_rel_comet: Vec<f64>,
    pub log_comet_mult: f64,
    pub l: Vec<f64>,
    pub full_l: f64,
    pub full_res_count: usize,
    pub full_res_keys: Vec<&'static str>,
    pub pairs: Vec<ResonantPair>,
    /// log10 of payout on a grand conjunction.
    pub log_full: f64,
}

const WORDS: usize = 3; // 79 resonance bits

fn mobius(f: &[f64], n: usize) -> Vec<f64> {
    let mut g = f.to_vec();
    for i in 0..n {
        let bit = 1 << i;
        for s in 0..g.len() {
            if s & bit != 0 {
                g[s] -= g[s ^ bit];
            }
        }
    }
    g
}

/// Index of the highest set bit (`31 - Math.clz32(S)`).
pub(crate) fn high_bit(s: usize) -> usize {
    (usize::BITS - 1 - s.leading_zeros()) as usize
}

pub fn compile_orrery(inp: &OrreryInput) -> Compiled {
    let n = inp.periods.len();
    let size = 1usize << n;
    let ps = &inp.periods;
    let lmp: Vec<f64> = ps
        .iter()
        .enumerate()
        .map(|(i, &p)| inp.log_masses[i] + log10(p))
        .collect();
    let r#ref = if n > 0 {
        jsmath::max_of(lmp.iter().copied())
    } else {
        0.0
    };
    let rel: Vec<f64> = lmp.iter().map(|&x| pow(10.0, x - r#ref)).collect();

    // Resonance bit per pair.
    let mut pair_idx = vec![-1i32; n * n];
    let mut pairs: Vec<ResonantPair> = Vec::new();
    let mut res_strength = [0f64; 80];
    let mut log_res = [0f64; 80];
    let ot = inp.overtones;
    for i in 0..n {
        for j in 0..i {
            let Some((a, b)) = ratio_ab(ps[i], ps[j]) else {
                continue;
            };
            if a > inp.limit {
                continue;
            }
            let def = res_by_ab(a, b).expect("a resonance within Limit 16");
            pair_idx[i * n + j] = def.index as i32;
            pair_idx[j * n + i] = def.index as i32;
            res_strength[def.index] = (inp.strength)(&def.key);
            log_res[def.index] = log10(1.0 + res_strength[def.index]);
            pairs.push(ResonantPair {
                i: j,
                j: i,
                key: &def.key,
                lcm: lcm_safe(ps[i], ps[j]),
            });
        }
    }

    let mut l = vec![0f64; size];
    let mut sum_rel = vec![0f64; size];
    let mut log_mult = vec![0f64; size];
    let mut bits = vec![0u32; size * WORDS];
    let mut log_f = vec![f64::NEG_INFINITY; size];
    let mut counts = if ot { vec![0u8; size * 80] } else { Vec::new() };
    l[0] = 1.0;
    for s in 1..size {
        let h = high_bit(s);
        let p = s ^ (1 << h);
        l[s] = lcm_safe(l[p], ps[h]);
        sum_rel[s] = sum_rel[p] + rel[h];
        for w in 0..WORDS {
            bits[s * WORDS + w] = bits[p * WORDS + w];
        }
        let mut lm = log_mult[p];
        if ot {
            counts.copy_within(p * 80..p * 80 + 80, s * 80);
        }
        for j in 0..h {
            if p & (1 << j) == 0 {
                continue;
            }
            let idx = pair_idx[h * n + j];
            if idx < 0 {
                continue;
            }
            let idx = idx as usize;
            let w = idx >> 5;
            let b = 1u32 << (idx & 31);
            if bits[s * WORDS + w] & b == 0 {
                bits[s * WORDS + w] |= b;
                lm += log_res[idx];
            } else if ot {
                let c = counts[s * 80 + idx] as f64;
                lm +=
                    res_log(res_strength[idx], c + 1.0, true) - res_log(res_strength[idx], c, true);
            }
            if ot {
                counts[s * 80 + idx] = counts[s * 80 + idx].wrapping_add(1);
            }
        }
        log_mult[s] = lm;
        if !inp.jet_only || s == size - 1 {
            log_f[s] = inp.log_g + r#ref + log10(sum_rel[s]) + lm;
        }
    }

    let mut k = f64::NEG_INFINITY;
    for &v in &log_f[1..] {
        if v > k {
            k = v;
        }
    }
    if k == f64::NEG_INFINITY {
        k = 0.0;
    }
    let mut f_rel = vec![0f64; size];
    for s in 1..size {
        f_rel[s] = if log_f[s] == f64::NEG_INFINITY {
            0.0
        } else {
            pow(10.0, log_f[s] - k)
        };
    }
    let cm = inp.comet_mult.unwrap_or(1.0);
    let mut f_rel_c = vec![0f64; size];
    for s in 1..size {
        f_rel_c[s] = if popcount(s) >= 2 {
            f_rel[s] * cm
        } else {
            f_rel[s]
        };
    }

    let full = size - 1;
    let mut full_res_keys: Vec<&'static str> = Vec::new();
    for p in &pairs {
        if !full_res_keys.contains(&p.key) {
            full_res_keys.push(p.key);
        }
    }
    Compiled {
        n,
        periods: ps.clone(),
        k,
        g_rel: mobius(&f_rel, n),
        g_rel_comet: mobius(&f_rel_c, n),
        log_f: log_f.clone(),
        f_rel,
        log_comet_mult: log10(cm),
        full_l: if n > 0 { l[full] } else { f64::INFINITY },
        l,
        full_res_count: full_res_keys.len(),
        full_res_keys,
        pairs,
        log_full: if n > 0 {
            log_f[full]
        } else {
            f64::NEG_INFINITY
        },
    }
}

fn truthy(x: f64) -> bool {
    x != 0.0 && !x.is_nan()
}

/// log10 of total payout over beats (b0, b1]; -Infinity when nothing pays.
pub fn payout_over(c: &Compiled, b0: f64, b1: f64, comet: bool) -> f64 {
    if b1 <= b0 || c.n == 0 {
        return f64::NEG_INFINITY;
    }
    let g = if comet { &c.g_rel_comet } else { &c.g_rel };
    let mut sum = 0.0;
    for t in 1..g.len() {
        let k = multiples_in(c.l[t], b0, b1);
        if truthy(k) {
            sum += g[t] * k;
        }
    }
    if sum > 0.0 {
        c.k + log10(sum)
    } else {
        f64::NEG_INFINITY
    }
}

/// log10 of the largest single-beat payout in (b0, b1].
pub fn brightest_in(c: &Compiled, b0: f64, b1: f64, comet: bool) -> f64 {
    let mut best = f64::NEG_INFINITY;
    for t in 1..c.log_f.len() {
        if c.log_f[t] == f64::NEG_INFINITY || !truthy(multiples_in(c.l[t], b0, b1)) {
            continue;
        }
        let v = c.log_f[t]
            + if comet && popcount(t) >= 2 {
                c.log_comet_mult
            } else {
                0.0
            };
        if v > best {
            best = v;
        }
    }
    best
}

/// log10 of average payout per beat over a long run (no comets).
pub fn avg_per_beat(c: &Compiled) -> f64 {
    let mut sum = 0.0;
    for t in 1..c.g_rel.len() {
        if c.l[t] != f64::INFINITY {
            sum += c.g_rel[t] / c.l[t];
        }
    }
    if sum > 0.0 {
        c.k + log10(sum)
    } else {
        f64::NEG_INFINITY
    }
}

/// Input of [`chord_value`] (`Omit<OrreryInput, 'jetOnly' | 'cometMult'>`).
pub struct ChordInput<'a> {
    pub periods: Vec<f64>,
    pub log_masses: Vec<f64>,
    pub strength: &'a dyn Fn(&str) -> f64,
    pub limit: f64,
    pub log_g: f64,
    pub overtones: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChordValue {
    pub log: f64,
    pub keys: Vec<String>,
}

/// The single chord of every sphere sounding together (used for Syzygies).
pub fn chord_value(inp: &ChordInput) -> ChordValue {
    let ps = &inp.periods;
    if ps.is_empty() {
        return ChordValue {
            log: f64::NEG_INFINITY,
            keys: Vec::new(),
        };
    }
    let lmp: Vec<f64> = ps
        .iter()
        .enumerate()
        .map(|(i, &p)| inp.log_masses[i] + log10(p))
        .collect();
    let r#ref = jsmath::max_of(lmp.iter().copied());
    let mut sum = 0.0;
    for &x in &lmp {
        sum += pow(10.0, x - r#ref);
    }
    let mut count: Vec<(String, f64)> = Vec::new();
    for i in 0..ps.len() {
        for j in 0..i {
            if let Some(r) = ratio_key(ps[i], ps[j])
                && r.a <= inp.limit
            {
                match count.iter_mut().find(|(k, _)| *k == r.key) {
                    Some(e) => e.1 += 1.0,
                    None => count.push((r.key, 1.0)),
                }
            }
        }
    }
    let mut lm = 0.0;
    for (k, c) in &count {
        lm += res_log((inp.strength)(k), *c, inp.overtones);
    }
    ChordValue {
        log: inp.log_g + r#ref + log10(sum) + lm,
        keys: count.into_iter().map(|(k, _)| k).collect(),
    }
}
