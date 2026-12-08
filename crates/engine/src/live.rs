//! The compiled live tuning of every Hall, cached per state version (`src/engine/live.ts`).

use crate::cache::version_of;
use crate::content::halls::HALLS;
use crate::derived::{
    comet_mult, gc_mult, has, limit, log_g, log_global, log_mass, period, strength,
};
use crate::jsmath::{self, log10, pow};
use crate::math::{lcm_safe, popcount};
use crate::state::GameState;
use crate::tuning::{
    ChordInput, Compiled, OrreryInput, avg_per_beat, chord_value, compile_orrery, high_bit,
};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub struct HallLive {
    pub hall: usize,
    pub idx: Vec<usize>,
    pub c: Compiled,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SyzData {
    /// Active Hall index for each bit.
    pub act: Vec<usize>,
    /// lcm of the Grand Conjunction intervals per subset of active Halls.
    pub lh: Vec<f64>,
    /// log10 of the union chord, and of the correction max(0, union − Σ GC).
    pub u_log: Vec<f64>,
    pub c_log: Vec<f64>,
    pub u_keys: Vec<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Live {
    pub version: u64,
    pub halls: Vec<HallLive>,
    pub syz: Option<SyzData>,
    /// Beat interval that "Engage at next Grand Conjunction" waits for.
    pub engage_l: f64,
    /// lcm over every active Hall.
    pub all_l: f64,
}

pub fn compile_hall(s: &GameState, h: usize, use_draft: bool) -> Option<HallLive> {
    compile_hall_with(s, h, use_draft, None)
}

/// log10 of how the draft's average income per beat would change with sphere `i` on period `p`
/// (0 when equal). None when `i` is not mounted in the draft, or when another sphere mounted in
/// the draft is on `p` (a draft that cannot be engaged).
pub fn draft_period_gain(s: &GameState, h: usize, i: usize, p: f64) -> Option<f64> {
    draft_period_gains(s, h, i, &[p]).pop().flatten()
}

/// [`draft_period_gain`] for each of `ps`, compiling the draft as it stands only once.
pub fn draft_period_gains(s: &GameState, h: usize, i: usize, ps: &[f64]) -> Vec<Option<f64>> {
    let hs = &s.halls[h];
    let in_draft = |x: &crate::state::SphereSlot| x.owned && x.draft_mounted;
    if !hs.spheres.get(i).is_some_and(in_draft) {
        return vec![None; ps.len()];
    }
    let Some(base) = compile_hall(s, h, true) else {
        return vec![None; ps.len()];
    };
    let before = avg_per_beat(&base.c);
    let taken: Vec<f64> = hs
        .spheres
        .iter()
        .enumerate()
        .filter(|&(j, x)| j != i && in_draft(x))
        .map(|(_, x)| period(&x.draft_gears))
        .collect();
    ps.iter()
        .map(|&p| {
            if taken.contains(&p) {
                return None;
            }
            let after = avg_per_beat(&compile_hall_with(s, h, true, Some((i, p)))?.c);
            Some(if after == before { 0.0 } else { after - before })
        })
        .collect()
}

/// [`compile_hall`] with sphere `over.0` on period `over.1`.
fn compile_hall_with(
    s: &GameState,
    h: usize,
    use_draft: bool,
    over: Option<(usize, f64)>,
) -> Option<HallLive> {
    let hs = &s.halls[h];
    if !hs.owned {
        return None;
    }
    let idx: Vec<usize> = hs
        .spheres
        .iter()
        .enumerate()
        .filter(|(_, x)| {
            x.owned
                && (if use_draft {
                    x.draft_mounted
                } else {
                    x.mounted
                })
        })
        .map(|(i, _)| i)
        .collect();
    if idx.is_empty() {
        return None;
    }
    let st = |k: &str| strength(s, k, Some(h));
    let c = compile_orrery(&OrreryInput {
        periods: idx
            .iter()
            .map(|&i| match over {
                Some((o, p)) if o == i => p,
                _ => period(if use_draft {
                    &hs.spheres[i].draft_gears
                } else {
                    &hs.spheres[i].gears
                }),
            })
            .collect(),
        log_masses: idx.iter().map(|&i| log_mass(s, h, i)).collect(),
        strength: &st,
        limit: limit(s),
        log_g: log_g(s, h),
        jet_only: HALLS[h].jet_only,
        comet_mult: Some(comet_mult(s)),
        overtones: has(s, "l.overtones"),
    });
    Some(HallLive { hall: h, idx, c })
}

pub fn build_syzygy(s: &GameState, halls: &[HallLive]) -> Option<SyzData> {
    let m = halls.len();
    if m < 2 {
        return None;
    }
    let size = 1usize << m;
    let mut lh = vec![0f64; size];
    let mut u_log = vec![f64::NEG_INFINITY; size];
    let mut c_log = vec![f64::NEG_INFINITY; size];
    let mut u_keys: Vec<Vec<String>> = vec![Vec::new(); size];
    lh[0] = 1.0;
    for hh in 1..size {
        let hi = high_bit(hh);
        lh[hh] = lcm_safe(lh[hh ^ (1 << hi)], halls[hi].c.full_l);
        if popcount(hh) < 2 {
            continue;
        }
        let mut ps: Vec<f64> = Vec::new();
        let mut lm: Vec<f64> = Vec::new();
        let mut sum_gc = 0.0;
        let mut r#ref = f64::NEG_INFINITY;
        for (k, hl) in halls.iter().enumerate() {
            if hh & (1 << k) != 0 {
                r#ref = jsmath::max(r#ref, hl.c.log_full);
            }
        }
        for (k, hl) in halls.iter().enumerate() {
            if hh & (1 << k) == 0 {
                continue;
            }
            sum_gc += pow(10.0, hl.c.log_full - r#ref);
            let gc = gc_mult(hl.hall);
            for (j, &i) in hl.idx.iter().enumerate() {
                ps.push(hl.c.periods[j]);
                lm.push(log_mass(s, hl.hall, i) + gc.map_or(0.0, log10));
            }
        }
        let st = |k: &str| strength(s, k, None);
        let u = chord_value(&ChordInput {
            periods: ps,
            log_masses: lm,
            strength: &st,
            limit: limit(s),
            log_g: log_global(s),
            overtones: has(s, "l.overtones"),
        });
        u_log[hh] = u.log;
        u_keys[hh] = u.keys;
        let diff = pow(10.0, u.log - r#ref) - sum_gc;
        if diff > 1e-12 * sum_gc {
            c_log[hh] = r#ref + log10(diff);
        }
    }
    Some(SyzData {
        act: halls.iter().map(|x| x.hall).collect(),
        lh,
        u_log,
        c_log,
        u_keys,
    })
}

/// The compiled live tuning, rebuilt only after `invalidate`.
pub fn live(s: &GameState) -> Arc<Live> {
    let v = version_of(s);
    if let Some(hit) = s.cache.get()
        && hit.version == v
    {
        return hit;
    }
    let halls: Vec<HallLive> = (0..4).filter_map(|h| compile_hall(s, h, false)).collect();
    let syz = build_syzygy(s, &halls);
    let mut all_l = 1.0;
    for h in &halls {
        all_l = lcm_safe(all_l, h.c.full_l);
    }
    let mut engage_l = all_l;
    if !(engage_l <= 1e12) {
        let fin: Vec<f64> = halls
            .iter()
            .map(|h| h.c.full_l)
            .filter(|&x| x <= 1e12)
            .collect();
        engage_l = if fin.is_empty() {
            f64::INFINITY
        } else {
            jsmath::max_of(fin)
        };
    }
    let out = Arc::new(Live {
        version: v,
        halls,
        syz,
        engage_l,
        all_l,
    });
    s.cache.put(out.clone());
    out
}

/// Number of beats in (b0, b1] on which exactly the Halls in H (bitmask over syz.act) reach their
/// Grand Conjunction.
pub fn exact_syzygy_counts(z: &SyzData, b0: f64, b1: f64) -> Vec<f64> {
    let size = z.lh.len();
    let m = high_bit(size);
    let mut cnt = vec![0f64; size];
    for hh in 1..size {
        cnt[hh] = if z.lh[hh] == f64::INFINITY {
            0.0
        } else {
            (b1 / z.lh[hh]).floor() - (b0 / z.lh[hh]).floor()
        };
    }
    // superset Möbius: exact(H) = Σ_{T ⊇ H} (−1)^{|T|−|H|} cnt(T)
    for i in 0..m {
        for hh in 0..size {
            if hh & (1 << i) == 0 {
                cnt[hh] -= cnt[hh | (1 << i)];
            }
        }
    }
    cnt
}
