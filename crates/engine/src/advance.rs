//! Time: beats, the crank, segments, comets and offline catch-up (`src/engine/advance.ts`).

use crate::actions::{engage, vigil_broken};
use crate::cache::invalidate;
use crate::comets::{comet_interval, normalize_comets};
use crate::content::economy::econ;
use crate::decimal::Decimal;
use crate::derived::{
    comet_mult, comet_window_sec, comets_on, has, has_axiom, insight_mult, limit, offline_cap_sec,
    tempo,
};
use crate::jsmath::{self, log10, pow};
use crate::live::{exact_syzygy_counts, live};
use crate::math::{log_add, multiples_in, popcount};
use crate::milestones::{after_segment, push_event};
use crate::resonance::{all_res, level_from_insight};
use crate::state::{GameEvent, GameState, ResState};
use crate::tuning::{brightest_in, payout_over};

#[derive(Clone, Debug, PartialEq)]
pub struct AdvanceReport {
    pub seconds: f64,
    pub beats: f64,
    pub lumen_log: f64,
    pub gcs: f64,
    pub syzygies: f64,
    pub comets: f64,
    pub comets_caught: f64,
    pub discoveries: Vec<String>,
    pub levels: f64,
    pub segments: f64,
}

pub fn new_report() -> AdvanceReport {
    AdvanceReport {
        seconds: 0.0,
        beats: 0.0,
        lumen_log: f64::NEG_INFINITY,
        gcs: 0.0,
        syzygies: 0.0,
        comets: 0.0,
        comets_caught: 0.0,
        discoveries: Vec::new(),
        levels: 0.0,
        segments: 0.0,
    }
}

impl Default for AdvanceReport {
    fn default() -> Self {
        new_report()
    }
}

pub fn dec_from_log(l: f64) -> Decimal {
    if l == f64::NEG_INFINITY || l.is_nan() {
        return Decimal::from(0.0);
    }
    let e = l.floor();
    Decimal::from_mantissa_exponent(pow(10.0, l - e), e)
}

const WRAP_AT: f64 = 1_125_899_906_842_624.0; // 2^50

fn truthy(x: f64) -> bool {
    x != 0.0 && !x.is_nan()
}

/// Advance the machine by whole beats from the current Epoch beat.
pub fn advance_beats(s: &mut GameState, beats: f64, comet: bool, rep: &mut AdvanceReport) {
    if beats <= 0.0 {
        return;
    }
    let l = live(s);
    let b0 = s.beat;
    let b1 = b0 + beats;
    let pays = s.vigil.as_deref() != Some("comet") || comet;
    let log_cm = log10(comet_mult(s));
    let im = insight_mult(s);
    let mut gained: Vec<(String, f64)> = Vec::new();
    let mut gain = |k: &str, v: f64| match gained.iter_mut().find(|(key, _)| key == k) {
        Some(e) => e.1 += v,
        None => gained.push((k.to_string(), 0.0 + v)),
    };
    let mut pay = f64::NEG_INFINITY;
    let mut bright = f64::NEG_INFINITY;
    let cm_log = |on: bool| if on { log_cm } else { 0.0 };

    for hl in &l.halls {
        let c = &hl.c;
        if pays {
            pay = log_add(pay, payout_over(c, b0, b1, comet));
        }
        let br = brightest_in(c, b0, b1, comet);
        if br > bright {
            bright = br;
        }
        let gcs = multiples_in(c.full_l, b0, b1);
        if truthy(gcs) {
            s.stats.gcs += gcs;
            rep.gcs += gcs;
            push_event(
                s,
                GameEvent::Gc {
                    hall: hl.hall,
                    log: c.log_full + cm_log(comet),
                },
            );
            if comet {
                s.comet_hit = true;
            }
            if !s.flags.truthy("dawnOpen")
                && c.n >= 6
                && c.log_full + cm_log(comet) >= econ().first_dawn_log
            {
                s.flags.set("dawnOpen");
                push_event(s, GameEvent::DawnOpen);
            }
        }
        for p in &c.pairs {
            let k = multiples_in(p.lcm, b0, b1);
            if truthy(k) {
                gain(p.key, p.lcm * k * im);
            }
        }
    }

    if let Some(z) = &l.syz {
        let ex = exact_syzygy_counts(z, b0, b1);
        let full = z.lh.len() - 1;
        let sym = if has_axiom(s, "sympathy") {
            econ().sympathy_insight
        } else {
            1.0
        };
        for hh in 1..=full {
            if popcount(hh) < 2 || ex[hh] <= 0.0 {
                continue;
            }
            if pays && z.c_log[hh] > f64::NEG_INFINITY {
                pay = log_add(pay, z.c_log[hh] + log10(ex[hh]) + cm_log(comet));
            }
            let ub = z.u_log[hh] + cm_log(comet);
            if ub > bright {
                bright = ub;
            }
            s.stats.syzygies += ex[hh];
            rep.syzygies += ex[hh];
            push_event(s, GameEvent::Syzygy { halls: hh, log: ub });
            for k in &z.u_keys[hh] {
                gain(k, z.lh[hh] * ex[hh] * im * sym);
            }
            if hh == full
                && z.act.len() == 4
                && limit(s) == 16.0
                && z.u_keys[hh].len() == all_res().len()
                && ub >= econ().great_chord_log
                && !s.ended
            {
                s.ended = true;
                push_event(s, GameEvent::Ended);
            }
        }
    }

    if pay > f64::NEG_INFINITY {
        let d = dec_from_log(pay);
        s.lumen = s.lumen + d;
        s.lumen_night = s.lumen_night + d;
        s.stats.lumen_total = s.stats.lumen_total + d;
        rep.lumen_log = log_add(rep.lumen_log, pay);
    }
    for (key, g) in gained {
        if !s.codex.contains_key(&key) {
            s.codex.insert(
                key.clone(),
                ResState {
                    insight: 0.0,
                    discovered: false,
                },
            );
        }
        let r = s.codex.get_mut(&key).expect("just inserted");
        let before = level_from_insight(r.insight);
        r.insight += g;
        let newly = !r.discovered;
        r.discovered = true;
        let after = level_from_insight(r.insight);
        if newly {
            rep.discoveries.push(key.clone());
            push_event(s, GameEvent::Discover { key: key.clone() });
        }
        if after > before {
            rep.levels += after - before;
            push_event(s, GameEvent::Level { key, level: after });
            invalidate(s);
        }
    }
    if bright > s.brightest {
        s.brightest = bright;
    }
    if s.vigil.as_deref().is_some_and(|v| !v.is_empty())
        && bright > s.vigil_best
        && !vigil_broken(s, false)
    {
        s.vigil_best = bright;
    }
    if bright > s.brightest_age {
        s.brightest_age = bright;
    }
    if bright > s.brightest_ever {
        s.brightest_ever = bright;
    }
    s.beat = b1;
    s.stats.beats += beats;
    rep.beats += beats;
    if s.beat >= WRAP_AT && l.all_l != f64::INFINITY {
        s.beat %= l.all_l;
    }
}

/// n turns of the crank, each one beat (spec 5.1, amended: after the Mainspring it can only run
/// 2 s ahead of the spring). Every turn is counted; returns how many moved the machine.
pub fn crank(s: &mut GameState, n: f64) -> f64 {
    if !(n >= 1.0) {
        return 0.0;
    }
    s.stats.crank_clicks += n;
    let t = tempo(s);
    let mut beats = n;
    if t > 0.0 {
        let max_lead = jsmath::max(1.0, (t * econ().crank_lead_sec).ceil());
        beats = jsmath::max(0.0, jsmath::min(n, max_lead - s.crank_lead));
        s.crank_lead += beats;
    }
    if !truthy(beats) {
        return 0.0;
    }
    let in_comet = comets_on(s)
        && s.comet_at >= 0.0
        && s.clock >= s.comet_at
        && s.clock < s.comet_at + comet_window_sec(s);
    advance_beats(s, beats, in_comet, &mut new_report());
    after_segment(s);
    beats
}

/// Options of [`advance_time`] (`AdvanceOpts`).
#[derive(Default)]
pub struct AdvanceOpts<'a> {
    pub offline: bool,
    /// Longest single segment in seconds.
    pub segment_sec: Option<f64>,
    /// Called after every segment (automation: the game passes `autoBuy`).
    pub on_segment: Option<&'a mut dyn FnMut(&mut GameState)>,
}

/// `advanceTime(s, seconds, opts)`.
pub fn advance_time(s: &mut GameState, seconds: f64, opts: AdvanceOpts) -> AdvanceReport {
    let mut rep = new_report();
    advance_time_with_report(s, seconds, opts, &mut rep);
    rep
}

/// `advanceTime(s, seconds, opts, rep)`: adds to an existing report.
pub fn advance_time_with_report(
    s: &mut GameState,
    seconds: f64,
    mut opts: AdvanceOpts,
    rep: &mut AdvanceReport,
) {
    let mut remaining = seconds;
    let mut guard = 0.0;
    while remaining > 1e-12 && {
        let g = guard;
        guard += 1.0;
        g < 1e6
    } {
        let t = tempo(s);
        let mut dt = jsmath::min(remaining, opts.segment_sec.unwrap_or(f64::INFINITY));
        let mut in_comet = false;
        if comets_on(s) {
            normalize_comets(s);
            let w = comet_window_sec(s);
            if s.clock < s.comet_at {
                dt = jsmath::min(dt, s.comet_at - s.clock);
            } else {
                in_comet = true;
                dt = jsmath::min(dt, s.comet_at + w - s.clock);
            }
        }
        let mut engage_now = false;
        let mut forced = -1.0;
        if s.queued_engage && t > 0.0 {
            let el = live(s).engage_l;
            if el != f64::INFINITY {
                let target = ((s.beat / el).floor() + 1.0) * el;
                let need = target - s.beat + s.crank_lead;
                let t_need = jsmath::max(0.0, (need - s.beat_frac) / t);
                if t_need <= dt {
                    dt = t_need;
                    engage_now = true;
                    forced = need;
                }
            }
        }
        let mut spring = 0.0;
        if t > 0.0 {
            if forced >= 0.0 {
                spring = forced;
                s.beat_frac = 0.0;
            } else {
                let x = s.beat_frac + dt * t;
                spring = (x + 1e-9).floor();
                s.beat_frac = jsmath::max(0.0, x - spring);
            }
        }
        let repay = jsmath::min(s.crank_lead, spring);
        s.crank_lead -= repay;
        advance_beats(s, spring - repay, in_comet, rep);
        s.clock += dt;
        s.night_time += dt;
        s.age_time += dt;
        if !opts.offline {
            s.stats.play_seconds += dt;
        }
        remaining -= dt;
        rep.seconds += dt;
        rep.segments += 1.0;
        if in_comet && s.clock >= s.comet_at + comet_window_sec(s) - 1e-9 {
            rep.comets += 1.0;
            if s.comet_hit {
                rep.comets_caught += 1.0;
                s.stats.comets += 1.0;
            }
            if s.comet_hit
                && econ().comet.lingers
                && has(s, "a.comet")
                && !s.flags.truthy("cometNight")
            {
                s.flags.set("cometNight");
                invalidate(s);
            }
            let caught = s.comet_hit;
            push_event(s, GameEvent::Comet { caught });
            s.comet_hit = false;
            s.comet_index += 1.0;
            s.comet_at += comet_interval(s, s.comet_index);
        }
        if engage_now && !engage(s) {
            s.queued_engage = false;
        }
        after_segment(s);
        if let Some(f) = opts.on_segment.as_mut() {
            f(s);
        }
    }
}

/// Catch up after the page was closed or hidden (capped by the mainspring).
pub fn catch_up(
    s: &mut GameState,
    gap_sec: f64,
    on_segment: Option<&mut dyn FnMut(&mut GameState)>,
) -> AdvanceReport {
    if !s.settings.offline || !(gap_sec > 0.0) {
        return new_report();
    }
    let sec = jsmath::min(gap_sec, offline_cap_sec(s));
    // Automation recompiles tunings when it buys, so run it on a coarser clock than the segments.
    let every = sec / 199.0;
    let mut last = f64::NEG_INFINITY;
    let mut hook = on_segment.map(|f| {
        move |st: &mut GameState| {
            if st.clock - last < every {
                return;
            }
            last = st.clock;
            f(st);
        }
    });
    advance_time(
        s,
        sec,
        AdvanceOpts {
            offline: true,
            segment_sec: Some(jsmath::max(1.0, sec / 2000.0)),
            on_segment: hook.as_mut().map(|h| h as &mut dyn FnMut(&mut GameState)),
        },
    )
}
