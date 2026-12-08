//! Vigils: Nights played under one rule, each with a permanent reward.

/// Ranks a Vigil can be kept to. The goals after the first are about nine tenths of what the
/// balance bot reaches within the rule in two hours (`VIGIL_PROBE`) at four stages: the first Age's
/// end, Limit 12, the 11-gear, Limit 16.
pub const MAX_RANK: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VigilDef {
    pub id: &'static str,
    pub name: &'static str,
    pub rule: &'static str,
    /// log10 of the Brightest Chord each rank needs, kept within the rule (`goals[0]` earns the
    /// reward; each rank after it adds to the Polestars an Age earns).
    pub goals: [f64; MAX_RANK],
    pub reward: &'static str,
}

pub const VIGILS: &[VigilDef] = &[
    VigilDef {
        id: "silence",
        name: "Silence",
        rule: "No 2-gear: odd periods only.",
        goals: [9.0, 24.0, 28.0, 38.0, 44.0],
        reward: "Octave-family resonances (2:1, 4:1, 8:1, 16:1) gain double strength.",
    },
    VigilDef {
        id: "three",
        name: "Three",
        rule: "At most three spheres mounted.",
        goals: [8.0, 13.0, 20.0, 24.0, 27.0],
        reward: "All mass ×5.",
    },
    VigilDef {
        id: "still",
        name: "The Still Hand",
        rule: "Only three Engages for the whole Night.",
        goals: [12.0, 33.0, 45.0, 58.0, 66.0],
        reward: "Tempo ×2.",
    },
    VigilDef {
        id: "long",
        name: "The Long Count",
        rule: "Every period must be at least 30.",
        goals: [14.0, 42.0, 54.0, 60.0, 76.0],
        reward: "+1 to the brightness used for Starlight, and the Zenith costs a quarter as much.",
    },
    VigilDef {
        id: "fog",
        name: "Fog",
        rule: "No Ephemeris, no draft preview, no Harmonist. Tune by ear and eye.",
        goals: [12.0, 43.0, 58.0, 73.0, 81.0],
        reward: "Insight ×2.",
    },
    VigilDef {
        id: "strangers",
        name: "Strangers",
        rule: "No two periods may share a factor.",
        goals: [10.0, 21.0, 26.0, 37.0, 40.0],
        reward: "Resonances between two primes (3:2, 5:3, 7:5 …) gain 50% strength.",
    },
    VigilDef {
        id: "comet",
        name: "The Comet",
        rule: "Chimes pay only inside comet windows; comets come four times as often.",
        goals: [13.0, 43.0, 58.0, 73.0, 80.0],
        reward: "Comet multiplier ×5.",
    },
    VigilDef {
        id: "lead",
        name: "Lead",
        rule: "No mass upgrades.",
        goals: [9.0, 36.0, 46.0, 58.0, 63.0],
        reward: "Mass costs grow ×1.18 per level instead of ×1.20.",
    },
];

/// `VIGIL_BY_ID.get(id)`.
pub fn vigil_by_id(id: &str) -> Option<&'static VigilDef> {
    VIGILS.iter().find(|v| v.id == id)
}
