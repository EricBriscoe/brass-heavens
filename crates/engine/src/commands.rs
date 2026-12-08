//! Every player action as a plain, serializable command (`src/engine/commands.ts`). The UI applies
//! commands; the playtest recorder logs them; the replay viewer re-applies them to re-simulate a
//! playthrough. The JSON shape is the TypeScript one: `{"c":"setGear","h":0,"i":1,"slot":0,"p":3}`.

use crate::actions::{
    buy, buy_max, engage, queue_engage, reset_draft, set_draft_period, set_gear, toggle_mount,
};
use crate::advance::crank;
use crate::cache::invalidate;
use crate::decimal::Decimal;
use crate::derived::{BuyItem, blocker, cost_of, primes_for};
use crate::harmonist::apply_periods;
use crate::jsmath;
use crate::prestige::{buy_axiom, buy_hall, buy_node, dawn, precess, raise_zenith, start_vigil};
use crate::state::{GameState, HarmonistGoal};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

/// Most turns one batched crank command may carry (a frame's worth of very fast presses).
pub const MAX_CRANK_BATCH: f64 = 100.0;

/// A change to `AutoSettings` (`{ c: 'auto', key, value }`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AutoSet {
    Mass(bool),
    Works(bool),
    Harmonist(bool),
    CometCatch(bool),
    Dawn(bool),
    HarmonistGoal(HarmonistGoal),
    DawnMinStarlight(f64),
}

impl AutoSet {
    pub fn key(&self) -> &'static str {
        match self {
            AutoSet::Mass(_) => "mass",
            AutoSet::Works(_) => "works",
            AutoSet::Harmonist(_) => "harmonist",
            AutoSet::CometCatch(_) => "cometCatch",
            AutoSet::Dawn(_) => "dawn",
            AutoSet::HarmonistGoal(_) => "harmonistGoal",
            AutoSet::DawnMinStarlight(_) => "dawnMinStarlight",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Crank {
        n: Option<f64>,
    },
    Buy {
        item: BuyItem,
    },
    BuyMax {
        item: BuyItem,
    },
    BuyAllMass,
    SetGear {
        h: usize,
        i: usize,
        slot: usize,
        p: f64,
    },
    SetDraftPeriod {
        h: usize,
        i: usize,
        p: f64,
    },
    ToggleMount {
        h: usize,
        i: usize,
    },
    ApplyPeriods {
        h: usize,
        idx: Vec<usize>,
        periods: Vec<f64>,
    },
    Engage,
    QueueEngage {
        on: bool,
    },
    ResetDraft,
    Dawn,
    StartVigil {
        id: String,
    },
    BuyNode {
        id: String,
    },
    Precess,
    RaiseZenith,
    BuyHall {
        h: usize,
    },
    BuyAxiom {
        id: String,
    },
    Auto(AutoSet),
}

impl Command {
    /// The `c` tag.
    pub fn name(&self) -> &'static str {
        match self {
            Command::Crank { .. } => "crank",
            Command::Buy { .. } => "buy",
            Command::BuyMax { .. } => "buyMax",
            Command::BuyAllMass => "buyAllMass",
            Command::SetGear { .. } => "setGear",
            Command::SetDraftPeriod { .. } => "setDraftPeriod",
            Command::ToggleMount { .. } => "toggleMount",
            Command::ApplyPeriods { .. } => "applyPeriods",
            Command::Engage => "engage",
            Command::QueueEngage { .. } => "queueEngage",
            Command::ResetDraft => "resetDraft",
            Command::Dawn => "dawn",
            Command::StartVigil { .. } => "startVigil",
            Command::BuyNode { .. } => "buyNode",
            Command::Precess => "precess",
            Command::RaiseZenith => "raiseZenith",
            Command::BuyHall { .. } => "buyHall",
            Command::BuyAxiom { .. } => "buyAxiom",
            Command::Auto(_) => "auto",
        }
    }
}

const HALLS_N: f64 = 4.0;
const SPHERES_N: f64 = 10.0;

/// `isInt(x, lo, hi)`: a JSON number that is an integer in [lo, hi].
fn int_in(x: Option<&Value>, lo: f64, hi: f64) -> Option<f64> {
    let v = x?.as_f64()?;
    (v.is_finite() && v.trunc() == v && v >= lo && v <= hi).then_some(v)
}

fn idx_in(x: Option<&Value>, hi: f64) -> Option<usize> {
    int_in(x, 0.0, hi).map(|v| v as usize)
}

fn id_of(x: Option<&Value>) -> Option<String> {
    let s = x?.as_str()?;
    let n = s.encode_utf16().count();
    (n > 0 && n <= 40).then(|| s.to_string())
}

fn parse_item(x: Option<&Value>) -> Option<BuyItem> {
    let o = x?.as_object()?;
    let kind = o.get("kind")?.as_str()?;
    let hs = || {
        Some((
            idx_in(o.get("hall"), HALLS_N - 1.0)?,
            idx_in(o.get("sphere"), SPHERES_N - 1.0)?,
        ))
    };
    match kind {
        "mainspring" => Some(BuyItem::Mainspring),
        "escapement" => Some(BuyItem::Escapement),
        "depth" => Some(BuyItem::Depth),
        "prime3" => Some(BuyItem::Prime3),
        "sphere" => hs().map(|(hall, sphere)| BuyItem::Sphere { hall, sphere }),
        "mass" => hs().map(|(hall, sphere)| BuyItem::Mass { hall, sphere }),
        _ => None,
    }
}

/// Check an untrusted value (from a log or the network) and return a well-formed command, or None.
pub fn parse_command(x: &Value) -> Option<Command> {
    let o = x.as_object()?;
    let c = o.get("c")?.as_str()?;
    let h = || idx_in(o.get("h"), HALLS_N - 1.0);
    let i = || idx_in(o.get("i"), SPHERES_N - 1.0);
    match c {
        "crank" => match o.get("n") {
            None => Some(Command::Crank { n: None }),
            n => int_in(n, 1.0, MAX_CRANK_BATCH).map(|n| Command::Crank { n: Some(n) }),
        },
        "buyAllMass" => Some(Command::BuyAllMass),
        "engage" => Some(Command::Engage),
        "resetDraft" => Some(Command::ResetDraft),
        "dawn" => Some(Command::Dawn),
        "precess" => Some(Command::Precess),
        "raiseZenith" => Some(Command::RaiseZenith),
        "buy" => parse_item(o.get("item")).map(|item| Command::Buy { item }),
        "buyMax" => parse_item(o.get("item")).map(|item| Command::BuyMax { item }),
        "setGear" => Some(Command::SetGear {
            h: h()?,
            i: i()?,
            slot: idx_in(o.get("slot"), 15.0)?,
            p: int_in(o.get("p"), 1.0, 13.0)?,
        }),
        "setDraftPeriod" => Some(Command::SetDraftPeriod {
            h: h()?,
            i: i()?,
            p: int_in(o.get("p"), 1.0, 1e9)?,
        }),
        "toggleMount" => Some(Command::ToggleMount { h: h()?, i: i()? }),
        "applyPeriods" => {
            let h = h()?;
            let idx = o.get("idx")?.as_array()?;
            let periods = o.get("periods")?.as_array()?;
            if idx.len() != periods.len() || idx.len() as f64 > SPHERES_N {
                return None;
            }
            let idx = idx
                .iter()
                .map(|v| idx_in(Some(v), SPHERES_N - 1.0))
                .collect::<Option<Vec<_>>>()?;
            let periods = periods
                .iter()
                .map(|v| int_in(Some(v), 1.0, 1e9))
                .collect::<Option<Vec<_>>>()?;
            Some(Command::ApplyPeriods { h, idx, periods })
        }
        "queueEngage" => o.get("on")?.as_bool().map(|on| Command::QueueEngage { on }),
        "startVigil" => id_of(o.get("id")).map(|id| Command::StartVigil { id }),
        "buyNode" => id_of(o.get("id")).map(|id| Command::BuyNode { id }),
        "buyAxiom" => id_of(o.get("id")).map(|id| Command::BuyAxiom { id }),
        "buyHall" => h().map(|h| Command::BuyHall { h }),
        "auto" => {
            let k = o.get("key")?.as_str()?;
            let v = o.get("value");
            let b = v.and_then(Value::as_bool);
            let set = match (k, b) {
                ("mass", Some(b)) => AutoSet::Mass(b),
                ("works", Some(b)) => AutoSet::Works(b),
                ("harmonist", Some(b)) => AutoSet::Harmonist(b),
                ("cometCatch", Some(b)) => AutoSet::CometCatch(b),
                ("dawn", Some(b)) => AutoSet::Dawn(b),
                ("harmonistGoal", _) => AutoSet::HarmonistGoal(HarmonistGoal::parse(v?.as_str()?)?),
                ("dawnMinStarlight", _) => {
                    let n = v?.as_f64()?;
                    if !(n.is_finite() && n >= 1.0) {
                        return None;
                    }
                    AutoSet::DawnMinStarlight(n.floor())
                }
                _ => return None,
            };
            Some(Command::Auto(set))
        }
        _ => None,
    }
}

impl TryFrom<&Value> for Command {
    type Error = ();
    fn try_from(v: &Value) -> Result<Self, ()> {
        parse_command(v).ok_or(())
    }
}

/// A JSON number as JavaScript writes it (integers without a fraction).
struct Num(f64);

impl Serialize for Num {
    fn serialize<S: Serializer>(&self, ser: S) -> Result<S::Ok, S::Error> {
        let x = self.0;
        if x.trunc() == x && x.abs() <= 9_007_199_254_740_991.0 {
            ser.serialize_i64(x as i64)
        } else {
            ser.serialize_f64(x)
        }
    }
}

struct Item<'a>(&'a BuyItem);

impl Serialize for Item<'_> {
    fn serialize<S: Serializer>(&self, ser: S) -> Result<S::Ok, S::Error> {
        let mut m = ser.serialize_map(None)?;
        m.serialize_entry("kind", self.0.kind())?;
        if let BuyItem::Sphere { hall, sphere } | BuyItem::Mass { hall, sphere } = self.0 {
            m.serialize_entry("hall", hall)?;
            m.serialize_entry("sphere", sphere)?;
        }
        m.end()
    }
}

impl Serialize for Command {
    fn serialize<S: Serializer>(&self, ser: S) -> Result<S::Ok, S::Error> {
        let mut m = ser.serialize_map(None)?;
        m.serialize_entry("c", self.name())?;
        match self {
            Command::Crank { n } => {
                if let Some(n) = n {
                    m.serialize_entry("n", &Num(*n))?;
                }
            }
            Command::Buy { item } | Command::BuyMax { item } => {
                m.serialize_entry("item", &Item(item))?;
            }
            Command::SetGear { h, i, slot, p } => {
                m.serialize_entry("h", h)?;
                m.serialize_entry("i", i)?;
                m.serialize_entry("slot", slot)?;
                m.serialize_entry("p", &Num(*p))?;
            }
            Command::SetDraftPeriod { h, i, p } => {
                m.serialize_entry("h", h)?;
                m.serialize_entry("i", i)?;
                m.serialize_entry("p", &Num(*p))?;
            }
            Command::ToggleMount { h, i } => {
                m.serialize_entry("h", h)?;
                m.serialize_entry("i", i)?;
            }
            Command::ApplyPeriods { h, idx, periods } => {
                m.serialize_entry("h", h)?;
                m.serialize_entry("idx", idx)?;
                let ps: Vec<Num> = periods.iter().map(|&p| Num(p)).collect();
                m.serialize_entry("periods", &ps)?;
            }
            Command::QueueEngage { on } => m.serialize_entry("on", on)?,
            Command::StartVigil { id } | Command::BuyNode { id } | Command::BuyAxiom { id } => {
                m.serialize_entry("id", id)?;
            }
            Command::BuyHall { h } => m.serialize_entry("h", h)?,
            Command::Auto(set) => {
                m.serialize_entry("key", set.key())?;
                match set {
                    AutoSet::Mass(b)
                    | AutoSet::Works(b)
                    | AutoSet::Harmonist(b)
                    | AutoSet::CometCatch(b)
                    | AutoSet::Dawn(b) => m.serialize_entry("value", b)?,
                    AutoSet::HarmonistGoal(g) => m.serialize_entry("value", g.as_str())?,
                    AutoSet::DawnMinStarlight(n) => m.serialize_entry("value", &Num(*n))?,
                }
            }
            Command::BuyAllMass
            | Command::Engage
            | Command::ResetDraft
            | Command::Dawn
            | Command::Precess
            | Command::RaiseZenith => {}
        }
        m.end()
    }
}

impl<'de> Deserialize<'de> for Command {
    fn deserialize<D: Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
        let v = Value::deserialize(de)?;
        parse_command(&v).ok_or_else(|| serde::de::Error::custom("not a valid command"))
    }
}

/// Spend on every owned sphere's mass, always buying the cheapest level next. Returns levels bought.
pub fn buy_all_mass(s: &mut GameState, max: f64) -> f64 {
    let mut items: Vec<BuyItem> = Vec::new();
    for (hall, h) in s.halls.iter().enumerate() {
        if !h.owned {
            continue;
        }
        for (sphere, x) in h.spheres.iter().enumerate() {
            if x.owned {
                items.push(BuyItem::Mass { hall, sphere });
            }
        }
    }
    let mut n = 0.0;
    while n < max {
        let mut best: Option<(BuyItem, Decimal)> = None;
        for it in &items {
            if blocker(s, it).is_some() {
                continue;
            }
            let c = cost_of(s, it);
            if best.as_ref().is_none_or(|(_, b)| c.lt(*b)) {
                best = Some((*it, c));
            }
        }
        match best {
            Some((it, _)) if buy(s, &it) => {}
            _ => break,
        }
        n += 1.0;
    }
    n
}

fn owned_sphere(s: &GameState, h: usize, i: usize) -> bool {
    s.halls
        .get(h)
        .is_some_and(|hall| hall.owned && hall.spheres.get(i).is_some_and(|x| x.owned))
}

/// Apply a command. Returns false (and changes nothing) if it is not legal right now.
pub fn apply_command(s: &mut GameState, cmd: &Command) -> bool {
    let ok = match cmd {
        // Cranking changes no tuning, so it skips the recompile below (level-ups invalidate
        // themselves).
        Command::Crank { n } => {
            return crank(s, jsmath::min(MAX_CRANK_BATCH, n.unwrap_or(1.0))) > 0.0;
        }
        Command::Buy { item } => buy(s, item),
        Command::BuyMax { item } => buy_max(s, item) > 0.0,
        Command::BuyAllMass => buy_all_mass(s, 3000.0) > 0.0,
        Command::SetGear { h, i, slot, p } => {
            let ok = owned_sphere(s, *h, *i)
                && *slot < s.halls[*h].spheres[*i].draft_gears.len()
                && (*p == 1.0 || primes_for(s, *h).contains(p));
            if ok {
                set_gear(s, *h, *i, *slot, *p);
            }
            ok
        }
        Command::SetDraftPeriod { h, i, p } => {
            owned_sphere(s, *h, *i) && set_draft_period(s, *h, *i, *p)
        }
        Command::ToggleMount { h, i } => {
            let ok = owned_sphere(s, *h, *i);
            if ok {
                toggle_mount(s, *h, *i);
            }
            ok
        }
        Command::ApplyPeriods { h, idx, periods } => {
            let ok = s.halls.get(*h).is_some_and(|x| x.owned)
                && idx.iter().all(|&i| owned_sphere(s, *h, i));
            if ok {
                apply_periods(s, *h, idx, periods);
            }
            ok
        }
        Command::Engage => engage(s),
        Command::QueueEngage { on } => {
            queue_engage(s, *on);
            true
        }
        Command::ResetDraft => {
            reset_draft(s);
            true
        }
        Command::Dawn => dawn(s, None),
        Command::StartVigil { id } => start_vigil(s, id),
        Command::BuyNode { id } => buy_node(s, id),
        Command::Precess => precess(s),
        Command::RaiseZenith => raise_zenith(s),
        Command::BuyHall { h } => buy_hall(s, *h),
        Command::BuyAxiom { id } => buy_axiom(s, id),
        Command::Auto(set) => {
            let a = &mut s.auto;
            match *set {
                AutoSet::Mass(b) => a.mass = b,
                AutoSet::Works(b) => a.works = b,
                AutoSet::Harmonist(b) => a.harmonist = b,
                AutoSet::CometCatch(b) => a.comet_catch = b,
                AutoSet::Dawn(b) => a.dawn = b,
                AutoSet::HarmonistGoal(g) => a.harmonist_goal = g,
                AutoSet::DawnMinStarlight(n) => a.dawn_min_starlight = n,
            }
            true
        }
    };
    if ok {
        invalidate(s);
    }
    ok
}
