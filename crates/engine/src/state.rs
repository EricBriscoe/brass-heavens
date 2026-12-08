//! The game state (`src/engine/state.ts`).

use crate::cache::LiveCache;
use crate::content::halls::HALLS;
use crate::content::spheres::SPHERES;
use crate::decimal::Decimal;
use crate::jsmath;

pub const SAVE_VERSION: f64 = 1.0;

/// A JavaScript object used as a string-keyed record (`Record<string, T>`): lookups by key, and
/// iteration in insertion order, as JavaScript gives for non-numeric keys.
#[derive(Clone, Debug, PartialEq)]
pub struct Record<V> {
    entries: Vec<(String, V)>,
}

impl<V> Default for Record<V> {
    fn default() -> Self {
        Record {
            entries: Vec::new(),
        }
    }
}

impl<V> Record<V> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, key: &str) -> Option<&V> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut V> {
        self.entries
            .iter_mut()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
    }

    /// `r[key] = value`: replaces in place, or appends a new key.
    pub fn insert(&mut self, key: impl Into<String>, value: V) -> Option<V> {
        let key = key.into();
        match self.get_mut(&key) {
            Some(v) => Some(std::mem::replace(v, value)),
            None => {
                self.entries.push((key, value));
                None
            }
        }
    }

    /// `delete r[key]`.
    pub fn remove(&mut self, key: &str) -> Option<V> {
        let i = self.entries.iter().position(|(k, _)| k == key)?;
        Some(self.entries.remove(i).1)
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    /// `Object.keys(r).length`.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|(k, _)| k.as_str())
    }

    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.entries.iter().map(|(_, v)| v)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &V)> {
        self.entries.iter().map(|(k, v)| (k.as_str(), v))
    }
}

impl Record<bool> {
    /// `!!r[key]`.
    pub fn truthy(&self, key: &str) -> bool {
        self.get(key) == Some(&true)
    }

    /// `r[key] = true`.
    pub fn set(&mut self, key: &str) {
        self.insert(key, true);
    }
}

impl<V> FromIterator<(String, V)> for Record<V> {
    fn from_iter<I: IntoIterator<Item = (String, V)>>(iter: I) -> Self {
        let mut r = Record::new();
        for (k, v) in iter {
            r.insert(k, v);
        }
        r
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SphereSlot {
    pub owned: bool,
    pub mass_level: f64,
    /// Live tuning. Gear values are primes, 1 = empty slot. Period = product.
    pub mounted: bool,
    pub gears: Vec<f64>,
    /// Workbench draft.
    pub draft_mounted: bool,
    pub draft_gears: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HallState {
    pub owned: bool,
    pub spheres: Vec<SphereSlot>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResState {
    pub insight: f64,
    pub discovered: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Star {
    pub night: f64,
    pub log_bright: f64,
    pub periods: Vec<f64>,
    pub x: f64,
    pub y: f64,
    pub mag: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notation {
    Scientific,
    Engineering,
    Named,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReducedMotion {
    System,
    On,
    Off,
}

/// `AutoSettings.harmonistGoal`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HarmonistGoal {
    Income,
    Bright,
}

macro_rules! str_enum {
    ($t:ty { $($v:ident = $s:literal),* $(,)? }) => {
        impl $t {
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$v => $s),* }
            }
            pub fn parse(s: &str) -> Option<Self> {
                match s { $($s => Some(Self::$v),)* _ => None }
            }
        }
    };
}
str_enum!(Notation { Scientific = "scientific", Engineering = "engineering", Named = "named" });
str_enum!(ReducedMotion { System = "system", On = "on", Off = "off" });
str_enum!(HarmonistGoal { Income = "income", Bright = "bright" });

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub notation: Notation,
    pub volume: f64,
    pub muted: bool,
    pub sound_prompted: bool,
    pub reduced_motion: ReducedMotion,
    pub text_scale: f64,
    pub offline: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AutoSettings {
    pub mass: bool,
    pub works: bool,
    pub harmonist: bool,
    pub harmonist_goal: HarmonistGoal,
    pub comet_catch: bool,
    pub dawn: bool,
    pub dawn_min_starlight: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stats {
    pub beats: f64,
    pub gcs: f64,
    pub syzygies: f64,
    pub comets: f64,
    pub crank_clicks: f64,
    pub play_seconds: f64,
    pub lumen_total: Decimal,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Works {
    pub mainspring: bool,
    pub escapement: f64,
    pub depth: f64,
    pub prime3: bool,
}

/// Something the UI may want to show or sound (`GameEvent`; transient, never saved).
#[derive(Clone, Debug, PartialEq)]
pub enum GameEvent {
    Discover {
        key: String,
    },
    Level {
        key: String,
        level: f64,
    },
    Gc {
        hall: usize,
        log: f64,
    },
    /// `halls` is a bitmask over the active Halls (`Live::syz.act`).
    Syzygy {
        halls: usize,
        log: f64,
    },
    Comet {
        caught: bool,
    },
    Journal {
        id: String,
    },
    Vigil {
        id: String,
    },
    DawnOpen,
    Ended,
}

impl GameEvent {
    /// The `t` tag of the TypeScript event.
    pub fn tag(&self) -> &'static str {
        match self {
            GameEvent::Discover { .. } => "discover",
            GameEvent::Level { .. } => "level",
            GameEvent::Gc { .. } => "gc",
            GameEvent::Syzygy { .. } => "syzygy",
            GameEvent::Comet { .. } => "comet",
            GameEvent::Journal { .. } => "journal",
            GameEvent::Vigil { .. } => "vigil",
            GameEvent::DawnOpen => "dawnOpen",
            GameEvent::Ended => "ended",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GameState {
    pub version: f64,
    /// A uint32 for every game the TypeScript code made; kept as a number, as in the save.
    pub seed: f64,
    pub lumen: Decimal,
    pub lumen_night: Decimal,

    /// Total simulated seconds ever; drives comets.
    pub clock: f64,
    pub night_time: f64,
    /// Seconds this Age has run (as `night_time`, it counts time simulated while away).
    pub age_time: f64,
    /// Levels of the Zenith raised this Age.
    pub zenith: f64,
    /// Beat within the current Epoch.
    pub beat: f64,
    pub beat_frac: f64,
    /// Beats the crank has run ahead of the spring.
    pub crank_lead: f64,

    pub works: Works,
    pub halls: Vec<HallState>,
    pub queued_engage: bool,
    pub engages_this_night: f64,

    pub night: f64,
    /// log10 of the Brightest Chord this Night / this Age / ever.
    pub brightest: f64,
    /// Brightest chord this Night sounded while the live tuning kept the Vigil's rule.
    pub vigil_best: f64,
    pub brightest_age: f64,
    pub brightest_ever: f64,

    pub codex: Record<ResState>,

    pub starlight: f64,
    pub starlight_age: f64,
    pub starlight_total: f64,
    pub best_age_starlight: f64,
    pub nodes: Record<bool>,
    pub stars: Vec<Star>,
    pub dawns: f64,

    pub vigil: Option<String>,
    pub vigils_done: Record<bool>,
    /// Rank each Vigil has been kept to, once past the first (a Vigil in `vigils_done` with no
    /// entry here is at rank 1).
    pub vigil_ranks: Record<f64>,

    pub age: f64,
    pub polestars: f64,
    pub polestars_total: f64,
    pub axioms: Record<bool>,
    pub precessions: f64,

    pub auto: AutoSettings,
    /// Index of the next comet and the clock time its window opens (-1 = not scheduled).
    pub comet_index: f64,
    pub comet_at: f64,
    /// A Grand Conjunction has landed in the current comet window.
    pub comet_hit: bool,

    pub journal: Record<f64>,
    pub journal_seen: f64,
    pub flags: Record<bool>,

    pub stats: Stats,
    pub ended: bool,
    pub settings: Settings,
    /// Real wall-clock ms at last save; set by the app, never read by the engine.
    pub saved_at: f64,

    /// Transient, not saved.
    pub events: Vec<GameEvent>,
    /// The compiled tuning, rebuilt after `invalidate` (the TypeScript WeakMap cache). Cloning a
    /// state starts a fresh cache, as a new object does in TypeScript.
    pub(crate) cache: LiveCache,
}

pub fn empty_sphere(depth: f64) -> SphereSlot {
    let n = if depth > 0.0 { depth as usize } else { 0 };
    let g = vec![1.0; n];
    SphereSlot {
        owned: false,
        mass_level: 0.0,
        mounted: false,
        gears: g.clone(),
        draft_mounted: false,
        draft_gears: g,
    }
}

pub fn new_halls(depth: f64) -> Vec<HallState> {
    (0..HALLS.len())
        .map(|h| HallState {
            owned: h == 0,
            spheres: SPHERES.iter().map(|_| empty_sphere(depth)).collect(),
        })
        .collect()
}

pub fn new_game(seed: f64) -> GameState {
    let mut s = GameState {
        version: SAVE_VERSION,
        seed: jsmath::to_uint32(seed) as f64,
        lumen: Decimal::ZERO,
        lumen_night: Decimal::ZERO,
        clock: 0.0,
        night_time: 0.0,
        age_time: 0.0,
        zenith: 0.0,
        beat: 0.0,
        beat_frac: 0.0,
        crank_lead: 0.0,
        works: Works {
            mainspring: false,
            escapement: 0.0,
            depth: 1.0,
            prime3: false,
        },
        halls: new_halls(1.0),
        queued_engage: false,
        engages_this_night: 0.0,
        night: 1.0,
        brightest: f64::NEG_INFINITY,
        vigil_best: f64::NEG_INFINITY,
        brightest_age: f64::NEG_INFINITY,
        brightest_ever: f64::NEG_INFINITY,
        codex: Record::new(),
        starlight: 0.0,
        starlight_age: 0.0,
        starlight_total: 0.0,
        best_age_starlight: 0.0,
        nodes: Record::new(),
        stars: Vec::new(),
        dawns: 0.0,
        vigil: None,
        vigils_done: Record::new(),
        vigil_ranks: Record::new(),
        age: 1.0,
        polestars: 0.0,
        polestars_total: 0.0,
        axioms: Record::new(),
        precessions: 0.0,
        auto: AutoSettings {
            mass: true,
            works: true,
            harmonist: false,
            harmonist_goal: HarmonistGoal::Income,
            comet_catch: true,
            dawn: false,
            dawn_min_starlight: 10.0,
        },
        comet_index: 0.0,
        comet_at: -1.0,
        comet_hit: false,
        journal: Record::new(),
        journal_seen: 0.0,
        flags: Record::new(),
        stats: Stats {
            beats: 0.0,
            gcs: 0.0,
            syzygies: 0.0,
            comets: 0.0,
            crank_clicks: 0.0,
            play_seconds: 0.0,
            lumen_total: Decimal::ZERO,
        },
        ended: false,
        settings: Settings {
            notation: Notation::Scientific,
            volume: 0.6,
            muted: true,
            sound_prompted: false,
            reduced_motion: ReducedMotion::System,
            text_scale: 1.0,
            offline: true,
        },
        saved_at: 0.0,
        events: Vec::new(),
        cache: LiveCache::default(),
    };
    let copper = &mut s.halls[0].spheres[0];
    copper.owned = true;
    copper.mounted = true;
    copper.draft_mounted = true;
    s
}
