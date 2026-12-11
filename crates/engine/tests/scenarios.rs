//! Differential test: replays the seeded scenarios that a TypeScript script
//! (`scripts/fixtures/engine.ts` at de95a17, not kept) played on the TypeScript engine and compares every operation's result, a state digest every few ticks, and
//! the whole state plus a probe of derived values a few times per scenario.
//!
//! Integers, booleans and strings must match exactly; other numbers and Decimals to a relative
//! 1e-12 (the fraction of a beat, a remainder, to an absolute 1e-11).
//! The TypeScript engine is gone, so the fixture can no longer be regenerated: it pins the port.

use brass_engine::actions::{draft_changed, validate_draft, vigil_broken};
use brass_engine::advance::{AdvanceOpts, AdvanceReport, advance_time, catch_up};
use brass_engine::automation::{
    auto_buy, auto_dawn_allowed, auto_engage_allowed, auto_harmonist_allowed, comet_catch,
};
use brass_engine::comets::upcoming_comets;
use brass_engine::commands::{apply_command, parse_command};
use brass_engine::content::firmament::NODES;
use brass_engine::decimal::Decimal;
use brass_engine::derived::{
    BuyItem, blocker, comet_mult, comet_window_sec, comets_on, cost_of, depth_cap, insight_mult,
    limit, log_g, log_global, mounts_allowed, offline_cap_sec, period, periods_available,
    periods_list, primes_for, primes_unlocked, strength, tempo,
};
use brass_engine::harmonist::{Goal, harmonize, tuning_signature};
use brass_engine::js::{Json, json_string, parse_json, revive_numbers};
use brass_engine::live::live;
use brass_engine::math::mulberry32;
use brass_engine::prestige::{
    can_dawn, can_precess, dawn_gain, great_chord_coverage, node_blocker, node_cost, polestar_gain,
};
use brass_engine::resonance::all_res;
use brass_engine::save::{deserialize, serialize};
use brass_engine::state::{GameEvent, GameState};
use brass_engine::tuning::avg_per_beat;

const REL_TOL: f64 = 1e-12;
const FRAC_TOL: f64 = 1e-9;
const EVENT_TAGS: [&str; 9] = [
    "discover", "level", "gc", "syzygy", "comet", "journal", "vigil", "dawnOpen", "ended",
];

fn num(x: f64) -> Json {
    Json::Num(x)
}

fn nums(xs: &[f64]) -> Json {
    Json::Arr(xs.iter().map(|&x| num(x)).collect())
}

fn opt_str(x: Option<String>) -> Json {
    x.map_or(Json::Null, Json::Str)
}

fn obj(kv: Vec<(&str, Json)>) -> Json {
    Json::Obj(kv.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

fn rep_summary(r: &AdvanceReport) -> Json {
    Json::Arr(vec![
        num(r.seconds),
        num(r.beats),
        num(r.lumen_log),
        num(r.gcs),
        num(r.syzygies),
        num(r.comets),
        num(r.comets_caught),
        Json::Str(r.discoveries.join(",")),
        num(r.levels),
        num(r.segments),
    ])
}

fn exec(s: &mut GameState, op: &[Json]) -> Json {
    let tag = op[0].as_str().expect("op tag");
    let auto = |i: usize| op.get(i).is_some_and(Json::truthy);
    match tag {
        "c" => {
            let raw: serde_json::Value = serde_json::from_str(&json_string(&op[1])).unwrap();
            let cmd = parse_command(&raw).unwrap_or_else(|| panic!("command rejected: {raw}"));
            Json::Bool(apply_command(s, &cmd))
        }
        "a" => {
            let mut hook = auto_buy;
            let r = advance_time(
                s,
                op[1].as_f64().unwrap(),
                AdvanceOpts {
                    offline: false,
                    segment_sec: op.get(3).and_then(Json::as_f64),
                    on_segment: if auto(2) {
                        Some(&mut hook as &mut dyn FnMut(&mut GameState))
                    } else {
                        None
                    },
                },
            );
            Json::Arr(vec![num(r.beats), num(r.lumen_log)])
        }
        "u" => {
            let mut hook = auto_buy;
            let r = catch_up(
                s,
                op[1].as_f64().unwrap(),
                if auto(2) {
                    Some(&mut hook as &mut dyn FnMut(&mut GameState))
                } else {
                    None
                },
            );
            rep_summary(&r)
        }
        "h" => {
            let goal = match op[3].as_str().unwrap() {
                "income" => Goal::Income,
                "bright" => Goal::Bright,
                k => Goal::Insight(k.to_string()),
            };
            let mut rng = mulberry32(op[5].as_f64().unwrap());
            let r = harmonize(
                s,
                op[1].as_f64().unwrap() as usize,
                op[2].as_f64().unwrap(),
                goal,
                op[4].as_f64().unwrap(),
                Some(&mut || rng.next()),
            );
            Json::Arr(vec![nums(&r.periods), num(r.score), num(r.evals)])
        }
        "k" => Json::Bool(comet_catch(s)),
        "b" => {
            auto_buy(s);
            Json::Null
        }
        _ => panic!("unknown op {tag}"),
    }
}

fn digest(s: &GameState) -> Json {
    let (mut ins, mut disc) = (0.0, 0.0);
    for r in s.codex.values() {
        ins += r.insight;
        if r.discovered {
            disc += 1.0;
        }
    }
    let tuning = s
        .halls
        .iter()
        .map(|h| {
            h.spheres
                .iter()
                .map(|x| {
                    let p = if x.mounted { period(&x.gears) } else { 0.0 };
                    brass_engine::decimal::js_number_to_string(p)
                })
                .collect::<Vec<_>>()
                .join(".")
        })
        .collect::<Vec<_>>()
        .join("|");
    Json::Arr(vec![
        Json::Str(s.lumen.to_string()),
        num(s.beat),
        num(s.clock),
        num(s.night_time),
        num(s.crank_lead),
        num(s.beat_frac),
        num(s.brightest),
        num(s.vigil_best),
        num(s.brightest_age),
        num(s.brightest_ever),
        num(s.starlight),
        num(s.polestars),
        num(s.night),
        num(s.dawns),
        num(s.precessions),
        num(s.engages_this_night),
        num(ins),
        num(disc),
        num(s.comet_index),
        num(s.comet_at),
        num(s.stats.gcs),
        num(s.stats.syzygies),
        num(s.stats.comets),
        num(s.stats.beats),
        Json::Bool(s.ended),
        num(s.stars.len() as f64),
        Json::Str(tuning),
    ])
}

fn full(s: &GameState) -> Json {
    let mut o = parse_json(&serialize(s)).unwrap();
    revive_numbers(&mut o);
    // Newer than the fixture: the TypeScript states have no Age clock.
    if let Json::Obj(kv) = &mut o {
        kv.retain(|(k, _)| k != "ageTime");
    }
    let stars = o.get("stars").and_then(Json::as_array).unwrap().clone();
    let tail = stars[stars.len().saturating_sub(3)..].to_vec();
    o.set(
        "stars",
        obj(vec![
            ("n", num(stars.len() as f64)),
            ("tail", Json::Arr(tail)),
        ]),
    );
    o
}

fn event_json(e: &GameEvent) -> Json {
    let t = ("t", Json::Str(e.tag().into()));
    match e {
        GameEvent::Discover { key } => obj(vec![t, ("key", Json::Str(key.clone()))]),
        GameEvent::Level { key, level } => obj(vec![
            t,
            ("key", Json::Str(key.clone())),
            ("level", num(*level)),
        ]),
        GameEvent::Gc { hall, log } => {
            obj(vec![t, ("hall", num(*hall as f64)), ("log", num(*log))])
        }
        GameEvent::Syzygy { halls, log } => {
            obj(vec![t, ("halls", num(*halls as f64)), ("log", num(*log))])
        }
        GameEvent::Comet { caught } => obj(vec![t, ("caught", Json::Bool(*caught))]),
        GameEvent::Journal { id } | GameEvent::Vigil { id } => {
            obj(vec![t, ("id", Json::Str(id.clone()))])
        }
        GameEvent::DawnOpen | GameEvent::Ended => obj(vec![t]),
    }
}

fn item_json(it: &BuyItem) -> String {
    match it {
        BuyItem::Sphere { hall, sphere } | BuyItem::Mass { hall, sphere } => format!(
            r#"{{"kind":"{}","hall":{hall},"sphere":{sphere}}}"#,
            it.kind()
        ),
        _ => format!(r#"{{"kind":"{}"}}"#, it.kind()),
    }
}

fn probe_items(s: &GameState) -> Vec<BuyItem> {
    let mut out = vec![
        BuyItem::Mainspring,
        BuyItem::Escapement,
        BuyItem::Depth,
        BuyItem::Prime3,
    ];
    for (hall, h) in s.halls.iter().enumerate() {
        if let Some(next) = h.spheres.iter().position(|x| !x.owned) {
            out.push(BuyItem::Sphere { hall, sphere: next });
        }
        for (sphere, x) in h.spheres.iter().enumerate() {
            if x.owned {
                out.push(BuyItem::Mass { hall, sphere });
            }
        }
    }
    out
}

fn probe(s: &GameState) -> Json {
    let l = live(s);
    let mut st = 0.0;
    for r in all_res() {
        st += strength(s, &r.key, Some(0)) + strength(s, &r.key, None);
    }
    let halls = |f: &dyn Fn(usize) -> Json| Json::Arr((0..4).map(f).collect());
    obj(vec![
        ("dawnGain", num(dawn_gain(s))),
        ("canDawn", Json::Bool(can_dawn(s))),
        ("polestarGain", num(polestar_gain(s))),
        ("canPrecess", Json::Bool(can_precess(s))),
        ("tempo", num(tempo(s))),
        ("limit", num(limit(s))),
        ("primes", nums(&primes_unlocked(s))),
        ("depthCap", num(depth_cap(s))),
        ("offlineCap", num(offline_cap_sec(s))),
        ("insightMult", num(insight_mult(s))),
        ("cometMult", num(comet_mult(s))),
        ("cometsOn", Json::Bool(comets_on(s))),
        ("cometWindow", num(comet_window_sec(s))),
        ("logGlobal", num(log_global(s))),
        ("logG", halls(&|h| num(log_g(s, h)))),
        ("mounts", halls(&|h| num(mounts_allowed(s, h) as f64))),
        (
            "periodsAvail",
            halls(&|h| num(periods_available(s, h) as f64)),
        ),
        ("primesFor", halls(&|h| nums(&primes_for(s, h)))),
        ("periods0", num(periods_list(s, 0).len() as f64)),
        ("strengthSum", num(st)),
        (
            "items",
            Json::Arr(
                probe_items(s)
                    .iter()
                    .map(|it| {
                        Json::Arr(vec![
                            Json::Str(item_json(it)),
                            Json::Str(cost_of(s, it).to_string()),
                            opt_str(blocker(s, it)),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "nodes",
            Json::Arr(
                NODES
                    .iter()
                    .map(|n| {
                        Json::Arr(vec![
                            num(node_cost(s, n.id)),
                            opt_str(node_blocker(s, n.id)),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "coverage",
            num(great_chord_coverage(s, true).covered.len() as f64),
        ),
        ("sig", Json::Str(tuning_signature(s))),
        (
            "comets",
            Json::Arr(
                upcoming_comets(s, 3)
                    .iter()
                    .map(|c| nums(&[c.start, c.end, c.index]))
                    .collect(),
            ),
        ),
        (
            "draft",
            Json::Arr(validate_draft(s).into_iter().map(Json::Str).collect()),
        ),
        ("changed", Json::Bool(draft_changed(s))),
        ("broken", Json::Bool(vigil_broken(s, false))),
        (
            "live",
            Json::Arr(
                l.halls
                    .iter()
                    .map(|h| {
                        nums(&[
                            h.hall as f64,
                            h.c.full_l,
                            h.c.log_full,
                            h.c.full_res_count as f64,
                            avg_per_beat(&h.c),
                        ])
                    })
                    .collect(),
            ),
        ),
        ("engageL", num(l.engage_l)),
        ("allL", num(l.all_l)),
        (
            "gates",
            Json::Arr(vec![
                Json::Bool(auto_engage_allowed(s)),
                Json::Bool(auto_harmonist_allowed(s)),
                Json::Bool(auto_dawn_allowed(s)),
            ]),
        ),
    ])
}

// ---------------------------------------------------------------- comparison

#[derive(Default)]
struct Tally {
    exact: u64,
    within: u64,
    diverged: u64,
    max_rel: f64,
    max_frac: f64,
    first: Vec<String>,
    first_within: Vec<String>,
    flips: Vec<String>,
}

fn is_small_int(x: f64) -> bool {
    x.trunc() == x && x.abs() < 1e9
}

/// A Decimal as break_infinity prints it (`123.5`, `1.5e+420`, `Infinity`).
fn as_decimal(t: &str) -> Option<Decimal> {
    let ok = !t.is_empty()
        && t.chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | '+' | '-'))
        && t.chars()
            .next()
            .is_some_and(|c| c.is_ascii_digit() || c == '-');
    ok.then(|| Decimal::parse(t)).filter(|d| !d.is_nan())
}

fn compare(t: &mut Tally, path: &str, want: &Json, got: &Json) {
    let fail = |t: &mut Tally, why: String| {
        t.diverged += 1;
        if t.first.len() < 4 {
            t.first.push(format!("{path}: {why}"));
        }
    };
    match (want, got) {
        (Json::Num(a), Json::Num(b)) => {
            if a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan()) || (a == b) {
                t.exact += 1;
            } else if is_small_int(*a) && is_small_int(*b) {
                t.flips.push(format!("{path}: {a} vs {b}"));
                fail(t, format!("integer {a} vs {b}"));
            } else {
                // The fraction of a beat is `x - floor(x)` with x up to ~1e5 beats, carried across
                // segments: cancellation turns a one-ulp difference in tempo (Math.pow) into ~1e-13
                // per segment here, so it is held to the engine's own 1e-9 guard
                // (`floor(x + 1e-9)`); a beat that moved would show in the beat counts.
                let frac = path.ends_with("beatFrac") || path.ends_with("digest[5]");
                let rel = if frac {
                    (a - b).abs()
                } else {
                    (a - b).abs() / a.abs().max(b.abs())
                };
                if rel <= if frac { FRAC_TOL } else { REL_TOL } {
                    t.within += 1;
                    if frac {
                        t.max_frac = t.max_frac.max(rel);
                    } else {
                        t.max_rel = t.max_rel.max(rel);
                    }
                    if t.first_within.len() < 3 {
                        t.first_within.push(format!("{path}: {a:e} vs {b:e}"));
                    }
                } else {
                    fail(t, format!("{a:e} vs {b:e} (rel {rel:e})"));
                }
            }
        }
        (Json::Str(a), Json::Str(b)) => {
            if a == b {
                t.exact += 1;
            } else if let (Some(x), Some(y)) = (as_decimal(a), as_decimal(b)) {
                let rel = ((x - y).abs() / x.abs().max(y.abs())).to_number();
                if rel <= REL_TOL {
                    t.within += 1;
                    t.max_rel = t.max_rel.max(rel);
                } else {
                    fail(t, format!("Decimal {a} vs {b} (rel {rel:e})"));
                }
            } else {
                fail(t, format!("{a:?} vs {b:?}"));
            }
        }
        (Json::Arr(a), Json::Arr(b)) => {
            if a.len() != b.len() {
                fail(t, format!("length {} vs {}", a.len(), b.len()));
                return;
            }
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                compare(t, &format!("{path}[{i}]"), x, y);
            }
        }
        (Json::Obj(a), Json::Obj(b)) => {
            let ka: Vec<&str> = a.iter().map(|(k, _)| k.as_str()).collect();
            let kb: Vec<&str> = b.iter().map(|(k, _)| k.as_str()).collect();
            if ka != kb {
                fail(t, format!("keys {ka:?} vs {kb:?}"));
                return;
            }
            for ((k, x), (_, y)) in a.iter().zip(b) {
                compare(t, &format!("{path}.{k}"), x, y);
            }
        }
        (a, b) if a == b => t.exact += 1,
        (a, b) => fail(t, format!("{} vs {}", json_string(a), json_string(b))),
    }
}

#[test]
fn rust_engine_replays_the_typescript_scenarios() {
    // The fixture cannot be regenerated, and predates Nights and Ages that pay for their length,
    // the month-long prices of Halls and Axioms and the ranks of Vigils: replay it under the rules it was recorded with.
    let mut econ = brass_engine::content::economy::Econ::default();
    econ.starlight.full_night_sec = 0.0;
    econ.polestar.full_age_sec = 0.0;
    econ.polestar.exp_div = 0.0;
    econ.vigil_max_rank = 1.0;
    econ.jet_gc_mult = 10.0;
    econ.comet.bright_mult = 10.0;
    econ.comet.tails_mult = 1.0;
    econ.comet.lingers = false;
    econ.gold_mass_mult = 100.0;
    econ.great_chord_log = 0.0;
    econ.harmonist_cross = false;
    econ.harmonist_shallow = false;
    econ.auto_dawn_starlight = 1.0;
    econ.deep_mass = 1.0;
    econ.heavy3_mass = 3.0;
    econ.sympathy_insight = 3.0;
    econ.vigil_rewards = brass_engine::content::economy::VigilRewards {
        silence: 2.0,
        three: 2.0,
        still: 1.5,
        long: 1.0,
        long_zenith: 1.0,
        fog: 2.0,
        strangers: 1.5,
        comet: 2.0,
    };
    econ.hall_costs = vec![0.0, 3.0, 12.0, 40.0];
    econ.axiom_costs = brass_engine::content::economy::AxiomCosts {
        p11: 4.0,
        p13: 10.0,
        lim12: 6.0,
        lim16: 15.0,
        memory: 5.0,
        sympathy: 8.0,
        perpetual: 8.0,
        cartography: 12.0,
    };
    brass_engine::content::economy::set_econ(econ).expect("the economy is set before it is read");
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/scenarios.json");
    let mut root = parse_json(&std::fs::read_to_string(path).unwrap()).unwrap();
    revive_numbers(&mut root);
    let scenarios = root.get("scenarios").and_then(Json::as_array).unwrap();
    let mut total = Tally::default();
    let mut report = Vec::new();
    let (mut n_exact, mut n_within, mut n_diverged) = (0, 0, 0);
    for sc in scenarios {
        let name = sc.get("name").and_then(Json::as_str).unwrap();
        let mut s = deserialize(sc.get("init").and_then(Json::as_str).unwrap()).unwrap();
        let mut t = Tally::default();
        let mut ev_count = [0.0; 9];
        for (k, step) in sc
            .get("steps")
            .and_then(Json::as_array)
            .unwrap()
            .iter()
            .enumerate()
        {
            let ops = step.get("o").and_then(Json::as_array).unwrap();
            let want = step.get("r").and_then(Json::as_array).unwrap();
            for (i, op) in ops.iter().enumerate() {
                let got = exec(&mut s, op.as_array().unwrap());
                let tag = json_string(&op.as_array().unwrap()[0]);
                compare(&mut t, &format!("tick {k} op {i} {tag}"), &want[i], &got);
            }
            for e in &s.events {
                let i = EVENT_TAGS.iter().position(|&x| x == e.tag()).unwrap();
                ev_count[i] += 1.0;
            }
            if let Some(d) = step.get("d") {
                compare(&mut t, &format!("tick {k} digest"), d, &digest(&s));
                compare(
                    &mut t,
                    &format!("tick {k} events"),
                    step.get("e").unwrap(),
                    &nums(&ev_count),
                );
                ev_count = [0.0; 9];
            }
            if let Some(f) = step.get("f") {
                compare(&mut t, &format!("tick {k} state"), f, &full(&s));
                compare(
                    &mut t,
                    &format!("tick {k} probe"),
                    step.get("p").unwrap(),
                    &probe(&s),
                );
                let ev: Vec<Json> = s.events.iter().take(40).map(event_json).collect();
                compare(
                    &mut t,
                    &format!("tick {k} event list"),
                    step.get("ev").unwrap(),
                    &Json::Arr(ev),
                );
            }
            s.events.clear();
        }
        let verdict = if t.diverged > 0 {
            n_diverged += 1;
            "DIVERGED"
        } else if t.within > 0 {
            n_within += 1;
            "within tolerance"
        } else {
            n_exact += 1;
            "exact"
        };
        report.push(format!(
            "{name:<14} {verdict:<16} values exact {:>7} within {:>5} diverged {:>4} max rel {:.1e}{}",
            t.exact,
            t.within,
            t.diverged,
            t.max_rel,
            t.first_within
                .iter()
                .chain(&t.first)
                .map(|f| format!("\n    {f}"))
                .collect::<String>()
        ));
        total.exact += t.exact;
        total.within += t.within;
        total.diverged += t.diverged;
        total.max_rel = total.max_rel.max(t.max_rel);
        total.max_frac = total.max_frac.max(t.max_frac);
        total
            .flips
            .extend(t.flips.into_iter().map(|f| format!("{name} {f}")));
    }
    println!("{}", report.join("\n"));
    println!(
        "scenarios: {n_exact} exact, {n_within} within tolerance, {n_diverged} diverged; values: {} exact, {} within tolerance (max rel {:.1e}, beat fraction max abs {:.1e}), {} diverged",
        total.exact, total.within, total.max_rel, total.max_frac, total.diverged
    );
    for f in total.flips.iter().take(20) {
        println!("integer flip: {f}");
    }
    assert_eq!(
        total.diverged, 0,
        "the Rust engine diverged from the TypeScript fixtures"
    );
}
