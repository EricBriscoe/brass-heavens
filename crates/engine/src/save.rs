//! Saves: JSON text and the `BH1:` export string (`src/engine/save.ts`). The format is the
//! TypeScript one byte for byte: camelCase keys in `newGame` order, Decimals as break_infinity
//! strings, non-finite numbers as `{"$n":"-Infinity"}`.

use crate::content::economy::econ;
use crate::content::vigils::MAX_RANK;
use crate::decimal::Decimal;
use crate::js::{Json, json_string_tagged, parse_json, revive_numbers};
use crate::lz::decompress_from_base64;
use crate::state::{
    AutoSettings, GameState, HallState, HarmonistGoal, Notation, Record, ReducedMotion, ResState,
    SAVE_VERSION, Settings, SphereSlot, Star, Stats, Works, new_game,
};
use std::fmt;

const PREFIX: &str = "BH1:";

/// Why a save was refused; the message is the one the TypeScript code throws.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveError(pub String);

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SaveError {}

fn damaged(what: &str) -> SaveError {
    SaveError(format!("Save is damaged: {what}"))
}

fn num(x: f64) -> Json {
    Json::Num(x)
}

fn nums(xs: &[f64]) -> Json {
    Json::Arr(xs.iter().map(|&x| Json::Num(x)).collect())
}

fn obj(kv: Vec<(&str, Json)>) -> Json {
    Json::Obj(kv.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

fn record<V>(r: &Record<V>, f: impl Fn(&V) -> Json) -> Json {
    Json::Obj(r.iter().map(|(k, v)| (k.to_string(), f(v))).collect())
}

fn sphere_json(x: &SphereSlot) -> Json {
    obj(vec![
        ("owned", Json::Bool(x.owned)),
        ("massLevel", num(x.mass_level)),
        ("mounted", Json::Bool(x.mounted)),
        ("gears", nums(&x.gears)),
        ("draftMounted", Json::Bool(x.draft_mounted)),
        ("draftGears", nums(&x.draft_gears)),
    ])
}

/// The state as the object `serialize` stringifies (events left out).
fn to_json(s: &GameState) -> Json {
    let w = &s.works;
    let a = &s.auto;
    let st = &s.stats;
    let se = &s.settings;
    let mut o = obj(vec![
        ("version", num(s.version)),
        ("seed", num(s.seed)),
        ("lumen", Json::Str(s.lumen.to_string())),
        ("lumenNight", Json::Str(s.lumen_night.to_string())),
        ("clock", num(s.clock)),
        ("nightTime", num(s.night_time)),
        ("beat", num(s.beat)),
        ("beatFrac", num(s.beat_frac)),
        ("crankLead", num(s.crank_lead)),
        (
            "works",
            obj(vec![
                ("mainspring", Json::Bool(w.mainspring)),
                ("escapement", num(w.escapement)),
                ("depth", num(w.depth)),
                ("prime3", Json::Bool(w.prime3)),
            ]),
        ),
        (
            "halls",
            Json::Arr(
                s.halls
                    .iter()
                    .map(|h| {
                        obj(vec![
                            ("owned", Json::Bool(h.owned)),
                            (
                                "spheres",
                                Json::Arr(h.spheres.iter().map(sphere_json).collect()),
                            ),
                        ])
                    })
                    .collect(),
            ),
        ),
        ("queuedEngage", Json::Bool(s.queued_engage)),
        ("engagesThisNight", num(s.engages_this_night)),
        ("night", num(s.night)),
        ("brightest", num(s.brightest)),
        ("vigilBest", num(s.vigil_best)),
        ("brightestAge", num(s.brightest_age)),
        ("brightestEver", num(s.brightest_ever)),
        (
            "codex",
            record(&s.codex, |r| {
                obj(vec![
                    ("insight", num(r.insight)),
                    ("discovered", Json::Bool(r.discovered)),
                ])
            }),
        ),
        ("starlight", num(s.starlight)),
        ("starlightAge", num(s.starlight_age)),
        ("starlightTotal", num(s.starlight_total)),
        ("bestAgeStarlight", num(s.best_age_starlight)),
        ("nodes", record(&s.nodes, |&b| Json::Bool(b))),
        (
            "stars",
            Json::Arr(
                s.stars
                    .iter()
                    .map(|x| {
                        obj(vec![
                            ("night", num(x.night)),
                            ("logBright", num(x.log_bright)),
                            ("periods", nums(&x.periods)),
                            ("x", num(x.x)),
                            ("y", num(x.y)),
                            ("mag", num(x.mag)),
                        ])
                    })
                    .collect(),
            ),
        ),
        ("dawns", num(s.dawns)),
        ("vigil", s.vigil.clone().map_or(Json::Null, Json::Str)),
        ("vigilsDone", record(&s.vigils_done, |&b| Json::Bool(b))),
        ("age", num(s.age)),
        ("polestars", num(s.polestars)),
        ("polestarsTotal", num(s.polestars_total)),
        ("axioms", record(&s.axioms, |&b| Json::Bool(b))),
        ("precessions", num(s.precessions)),
        (
            "auto",
            obj(vec![
                ("mass", Json::Bool(a.mass)),
                ("works", Json::Bool(a.works)),
                ("harmonist", Json::Bool(a.harmonist)),
                ("harmonistGoal", Json::Str(a.harmonist_goal.as_str().into())),
                ("cometCatch", Json::Bool(a.comet_catch)),
                ("dawn", Json::Bool(a.dawn)),
                ("dawnMinStarlight", num(a.dawn_min_starlight)),
            ]),
        ),
        ("cometIndex", num(s.comet_index)),
        ("cometAt", num(s.comet_at)),
        ("cometHit", Json::Bool(s.comet_hit)),
        ("journal", record(&s.journal, |&n| num(n))),
        ("journalSeen", num(s.journal_seen)),
        ("flags", record(&s.flags, |&b| Json::Bool(b))),
        (
            "stats",
            obj(vec![
                ("beats", num(st.beats)),
                ("gcs", num(st.gcs)),
                ("syzygies", num(st.syzygies)),
                ("comets", num(st.comets)),
                ("crankClicks", num(st.crank_clicks)),
                ("playSeconds", num(st.play_seconds)),
                ("lumenTotal", Json::Str(st.lumen_total.to_string())),
            ]),
        ),
        ("ended", Json::Bool(s.ended)),
        (
            "settings",
            obj(vec![
                ("notation", Json::Str(se.notation.as_str().into())),
                ("volume", num(se.volume)),
                ("muted", Json::Bool(se.muted)),
                ("soundPrompted", Json::Bool(se.sound_prompted)),
                (
                    "reducedMotion",
                    Json::Str(se.reduced_motion.as_str().into()),
                ),
                ("textScale", num(se.text_scale)),
                ("offline", Json::Bool(se.offline)),
            ]),
        ),
        ("savedAt", num(s.saved_at)),
    ]);
    // Newer than the TypeScript format: written only once it holds something, so a save that
    // never had it reads back byte for byte.
    if s.age_time > 0.0 {
        o.set("ageTime", num(s.age_time));
    }
    if s.zenith > 0.0 {
        o.set("zenith", num(s.zenith));
    }
    if !s.vigil_ranks.is_empty() {
        o.set("vigilRanks", record(&s.vigil_ranks, |&n| num(n)));
    }
    o
}

pub fn serialize(s: &GameState) -> String {
    json_string_tagged(&to_json(s))
}

/// Copy known keys from raw onto base; plain objects are merged one level deep.
fn merge(base: &mut Json, raw: &Json) {
    let Json::Obj(kv) = raw else {
        return;
    };
    for (k, v) in kv {
        match (base.get_mut(k), v) {
            (Some(b @ Json::Obj(_)), Json::Obj(inner)) => {
                for (ik, iv) in inner {
                    b.set(ik, iv.clone());
                }
            }
            _ => base.set(k, v.clone()),
        }
    }
}

/// `new Decimal(v)` for a saved Lumen value.
fn dec(v: &Json, what: &str) -> Result<Decimal, SaveError> {
    let d = match v {
        Json::Num(x) => Decimal::from(*x),
        Json::Str(t) => {
            let d = Decimal::parse(t);
            if d.is_nan() && !t.contains('e') && t != "NaN" {
                return Err(SaveError(format!("[DecimalError] Invalid argument: {t}")));
            }
            d
        }
        _ => return Err(damaged(what)),
    };
    if d.is_nan() {
        return Err(damaged(what));
    }
    Ok(d)
}

fn nullish_or<'a>(v: Option<&'a Json>, default: &'a Json) -> &'a Json {
    match v {
        None | Some(Json::Null) => default,
        Some(x) => x,
    }
}

/// Typed reads from the merged save; anything the engine could not run on is "damaged".
struct Fields<'a> {
    o: &'a Json,
    what: &'a str,
}

impl<'a> Fields<'a> {
    fn of(v: Option<&'a Json>, what: &'a str) -> Result<Self, SaveError> {
        match v {
            Some(o @ Json::Obj(_)) => Ok(Fields { o, what }),
            _ => Err(damaged(what)),
        }
    }

    fn num(&self, k: &str) -> Result<f64, SaveError> {
        self.o
            .get(k)
            .and_then(Json::as_f64)
            .ok_or_else(|| damaged(self.what))
    }

    /// A flag: missing or null reads as false (JavaScript only tests these for truthiness).
    fn flag(&self, k: &str) -> Result<bool, SaveError> {
        match self.o.get(k) {
            None | Some(Json::Null) => Ok(false),
            Some(Json::Bool(b)) => Ok(*b),
            Some(_) => Err(damaged(self.what)),
        }
    }

    fn str(&self, k: &str) -> Result<&'a str, SaveError> {
        self.o
            .get(k)
            .and_then(Json::as_str)
            .ok_or_else(|| damaged(self.what))
    }

    fn nums(&self, k: &str) -> Result<Vec<f64>, SaveError> {
        let a = self
            .o
            .get(k)
            .and_then(Json::as_array)
            .ok_or_else(|| damaged(self.what))?;
        a.iter()
            .map(|x| x.as_f64().ok_or_else(|| damaged(self.what)))
            .collect()
    }

    fn record<V>(
        &self,
        k: &str,
        f: impl Fn(&'a Json) -> Option<V>,
    ) -> Result<Record<V>, SaveError> {
        match self.o.get(k) {
            Some(Json::Obj(kv)) => kv
                .iter()
                .map(|(key, v)| f(v).map(|v| (key.clone(), v)).ok_or_else(|| damaged(k)))
                .collect(),
            _ => Err(damaged(k)),
        }
    }
}

fn bool_value(v: &Json) -> Option<bool> {
    match v {
        Json::Bool(b) => Some(*b),
        _ => None,
    }
}

fn read_sphere(v: &Json, depth: f64) -> Result<SphereSlot, SaveError> {
    let f = Fields::of(Some(v), "spheres")?;
    let mut x = SphereSlot {
        owned: f.flag("owned")?,
        mass_level: f.num("massLevel")?,
        mounted: f.flag("mounted")?,
        gears: f.nums("gears")?,
        draft_mounted: f.flag("draftMounted")?,
        draft_gears: f.nums("draftGears")?,
    };
    while (x.gears.len() as f64) < depth {
        x.gears.push(1.0);
    }
    while (x.draft_gears.len() as f64) < depth {
        x.draft_gears.push(1.0);
    }
    Ok(x)
}

fn read_state(
    m: &Json,
    lumen: Decimal,
    lumen_night: Decimal,
    lumen_total: Decimal,
) -> Result<GameState, SaveError> {
    let top = Fields::of(Some(m), "save")?;
    let field = |k: &str| -> Result<f64, SaveError> {
        m.get(k).and_then(Json::as_f64).ok_or_else(|| damaged(k))
    };
    let flag = |k: &str| -> Result<bool, SaveError> { Fields { o: m, what: k }.flag(k) };

    let w = Fields::of(m.get("works"), "works")?;
    let works = Works {
        mainspring: w.flag("mainspring")?,
        escapement: w.num("escapement")?,
        depth: w.num("depth")?,
        prime3: w.flag("prime3")?,
    };
    // Already checked in `deserialize` (a new game's depth is in range too); kept here because
    // the gears are padded to this depth below.
    if !(works.depth >= 1.0 && works.depth < econ().depth_costs.len() as f64) {
        return Err(damaged("works"));
    }

    let halls = m
        .get("halls")
        .and_then(Json::as_array)
        .ok_or_else(|| damaged("halls"))?
        .iter()
        .map(|h| {
            let f = Fields::of(Some(h), "halls")?;
            Ok(HallState {
                owned: f.flag("owned")?,
                spheres: h
                    .get("spheres")
                    .and_then(Json::as_array)
                    .ok_or_else(|| damaged("halls"))?
                    .iter()
                    .map(|x| read_sphere(x, works.depth))
                    .collect::<Result<_, _>>()?,
            })
        })
        .collect::<Result<Vec<_>, SaveError>>()?;

    let codex = top.record("codex", |v| {
        let r = Fields::of(Some(v), "codex").ok()?;
        Some(ResState {
            insight: r.num("insight").ok()?,
            discovered: r.flag("discovered").ok()?,
        })
    })?;

    let stars = m
        .get("stars")
        .and_then(Json::as_array)
        .ok_or_else(|| damaged("stars"))?
        .iter()
        .map(|v| {
            let f = Fields::of(Some(v), "stars")?;
            Ok(Star {
                night: f.num("night")?,
                log_bright: f.num("logBright")?,
                periods: f.nums("periods")?,
                x: f.num("x")?,
                y: f.num("y")?,
                mag: f.num("mag")?,
            })
        })
        .collect::<Result<Vec<_>, SaveError>>()?;

    let vigil = match m.get("vigil") {
        None | Some(Json::Null) => None,
        Some(Json::Str(v)) => Some(v.clone()),
        Some(_) => return Err(damaged("vigil")),
    };

    let a = Fields::of(m.get("auto"), "auto")?;
    let auto = AutoSettings {
        mass: a.flag("mass")?,
        works: a.flag("works")?,
        harmonist: a.flag("harmonist")?,
        harmonist_goal: HarmonistGoal::parse(a.str("harmonistGoal")?)
            .ok_or_else(|| damaged("auto"))?,
        comet_catch: a.flag("cometCatch")?,
        dawn: a.flag("dawn")?,
        dawn_min_starlight: a.num("dawnMinStarlight")?,
    };

    let st = Fields::of(m.get("stats"), "stats")?;
    let stats = Stats {
        beats: st.num("beats")?,
        gcs: st.num("gcs")?,
        syzygies: st.num("syzygies")?,
        comets: st.num("comets")?,
        crank_clicks: st.num("crankClicks")?,
        play_seconds: st.num("playSeconds")?,
        lumen_total,
    };

    let se = Fields::of(m.get("settings"), "settings")?;
    let settings = Settings {
        notation: Notation::parse(se.str("notation")?).ok_or_else(|| damaged("settings"))?,
        volume: se.num("volume")?,
        muted: se.flag("muted")?,
        sound_prompted: se.flag("soundPrompted")?,
        reduced_motion: ReducedMotion::parse(se.str("reducedMotion")?)
            .ok_or_else(|| damaged("settings"))?,
        text_scale: se.num("textScale")?,
        offline: se.flag("offline")?,
    };

    let mut s = new_game(0.0);
    s.version = SAVE_VERSION;
    s.seed = field("seed")?;
    s.lumen = lumen;
    s.lumen_night = lumen_night;
    s.clock = field("clock")?;
    s.night_time = field("nightTime")?;
    s.age_time = match m.get("ageTime") {
        None => 0.0,
        Some(Json::Num(x)) if x.is_finite() && *x >= 0.0 => *x,
        Some(_) => return Err(damaged("ageTime")),
    };
    s.zenith = match m.get("zenith") {
        None => 0.0,
        Some(Json::Num(x)) if x.is_finite() && *x >= 1.0 && x.fract() == 0.0 => *x,
        Some(_) => return Err(damaged("zenith")),
    };
    s.beat = field("beat")?;
    s.beat_frac = field("beatFrac")?;
    s.crank_lead = field("crankLead")?;
    s.works = works;
    s.halls = halls;
    s.queued_engage = flag("queuedEngage")?;
    s.engages_this_night = field("engagesThisNight")?;
    s.night = field("night")?;
    s.brightest = field("brightest")?;
    s.vigil_best = field("vigilBest")?;
    s.brightest_age = field("brightestAge")?;
    s.brightest_ever = field("brightestEver")?;
    s.codex = codex;
    s.starlight = field("starlight")?;
    s.starlight_age = field("starlightAge")?;
    s.starlight_total = field("starlightTotal")?;
    s.best_age_starlight = field("bestAgeStarlight")?;
    s.nodes = top.record("nodes", bool_value)?;
    s.stars = stars;
    s.dawns = field("dawns")?;
    s.vigil = vigil;
    s.vigils_done = top.record("vigilsDone", bool_value)?;
    s.vigil_ranks = match m.get("vigilRanks") {
        None => Record::new(),
        Some(_) => top.record("vigilRanks", |v| {
            v.as_f64()
                .filter(|r| r.fract() == 0.0 && (2.0..=MAX_RANK as f64).contains(r))
        })?,
    };
    s.age = field("age")?;
    s.polestars = field("polestars")?;
    s.polestars_total = field("polestarsTotal")?;
    s.axioms = top.record("axioms", bool_value)?;
    s.precessions = field("precessions")?;
    s.auto = auto;
    s.comet_index = field("cometIndex")?;
    s.comet_at = field("cometAt")?;
    s.comet_hit = flag("cometHit")?;
    s.journal = top.record("journal", Json::as_f64)?;
    s.journal_seen = field("journalSeen")?;
    s.flags = top.record("flags", bool_value)?;
    s.stats = stats;
    s.ended = flag("ended")?;
    s.settings = settings;
    s.saved_at = field("savedAt")?;
    s.events = Vec::new();
    Ok(s)
}

/// Load a save. Accepts everything the TypeScript `deserialize` accepts that the engine can run
/// on; keys the game does not know are dropped.
pub fn deserialize(text: &str) -> Result<GameState, SaveError> {
    let mut raw = parse_json(text).map_err(SaveError)?;
    revive_numbers(&mut raw);
    let version = match raw.get("version") {
        Some(Json::Num(v)) if raw.is_obj() => *v,
        _ => return Err(SaveError("Not a Brass Heavens save.".into())),
    };
    if version > SAVE_VERSION {
        return Err(SaveError(
            "This save comes from a newer version of the game.".into(),
        ));
    }
    if version < SAVE_VERSION {
        // No migrations exist yet; TypeScript fails here with a TypeError.
        return Err(damaged("version"));
    }
    for k in ["lumen", "halls", "works", "codex", "stats", "seed"] {
        if raw.get(k).is_none() {
            return Err(damaged(&format!("missing {k}")));
        }
    }
    let halls_ok = raw.get("halls").and_then(Json::as_array).is_some_and(|hs| {
        hs.len() == 4
            && hs.iter().all(|h| {
                h.get("spheres")
                    .and_then(Json::as_array)
                    .is_some_and(|sp| sp.len() == 10)
            })
    });
    if !halls_ok {
        return Err(damaged("halls"));
    }
    // Gear trains are filled out to the depth, so a crafted depth must not run away (as in
    // TypeScript, before anything else is read).
    if let Some(d) = raw.get("works").and_then(|w| w.get("depth")) {
        let ok = matches!(d, Json::Num(n)
            if n.fract() == 0.0 && *n >= 1.0 && *n < econ().depth_costs.len() as f64);
        if !ok {
            return Err(damaged("works"));
        }
    }
    let mut m = to_json(&new_game(0.0));
    merge(&mut m, &raw);
    let zero = Json::Num(0.0);
    let lumen = dec(raw.get("lumen").expect("checked above"), "lumen")?;
    let lumen_night = dec(nullish_or(raw.get("lumenNight"), &zero), "lumenNight")?;
    let lumen_total = dec(
        nullish_or(raw.get("stats").and_then(|x| x.get("lumenTotal")), &zero),
        "lumenTotal",
    )?;
    if !m.get("stats").is_some_and(Json::is_obj) {
        return Err(damaged("stats"));
    }
    for h in m
        .get("halls")
        .and_then(Json::as_array)
        .expect("checked above")
    {
        for sp in h
            .get("spheres")
            .and_then(Json::as_array)
            .expect("checked above")
        {
            let ok = sp.get("gears").and_then(Json::as_array).is_some()
                && sp.get("draftGears").and_then(Json::as_array).is_some()
                && sp.get("massLevel").and_then(Json::as_f64).is_some();
            if !ok {
                return Err(damaged("spheres"));
            }
        }
    }
    read_state(&m, lumen, lumen_night, lumen_total)
}

/// lz-string's `compressToBase64`. The lz-str crate (0.2.1) pads one `=` too many, so the padding
/// is redone the way the JavaScript library does it.
fn compress_to_base64(text: &str) -> String {
    let mut out = lz_str::compress_to_base64(text)
        .trim_end_matches('=')
        .to_string();
    let pad = match out.len() % 4 {
        1 => "===",
        2 => "==",
        3 => "=",
        _ => "",
    };
    out.push_str(pad);
    out
}

pub fn export_string(s: &GameState) -> String {
    format!("{PREFIX}{}", compress_to_base64(&serialize(s)))
}

/// `String.prototype.trim`: JavaScript white space and line terminators.
fn js_trim(s: &str) -> &str {
    s.trim_matches(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}')
}

/// Longest save text an export string may expand to, in UTF-16 code units (4 Mi: a full sky of
/// 1,500 stars is about 0.25 Mi). Longer is refused as damaged.
pub const MAX_SAVE_UNITS: usize = 1 << 22;

pub fn import_string(text: &str) -> Result<GameState, SaveError> {
    let t = js_trim(text);
    let Some(body) = t.strip_prefix(PREFIX) else {
        return Err(SaveError("That is not a Brass Heavens save string.".into()));
    };
    // lz-string has no limit on the output; ours stops at MAX_SAVE_UNITS. Where lz-string throws
    // (a TypeError on some corrupt bodies), this is also "damaged".
    let json = decompress_from_base64(body, MAX_SAVE_UNITS)
        .ok()
        .flatten()
        .and_then(|w| String::from_utf16(&w).ok())
        .filter(|j| !j.is_empty())
        .ok_or_else(|| SaveError("That save string is damaged.".into()))?;
    deserialize(&json)
}
