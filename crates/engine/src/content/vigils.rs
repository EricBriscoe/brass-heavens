//! Vigils: Nights played under one rule, each with a permanent reward.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VigilDef {
    pub id: &'static str,
    pub name: &'static str,
    pub rule: &'static str,
    /// log10 of the Brightest Chord needed.
    pub goal: f64,
    pub reward: &'static str,
}

pub const VIGILS: &[VigilDef] = &[
    VigilDef {
        id: "silence",
        name: "Silence",
        rule: "No 2-gear: odd periods only.",
        goal: 9.0,
        reward: "Octave-family resonances (2:1, 4:1, 8:1, 16:1) gain double strength.",
    },
    VigilDef {
        id: "three",
        name: "Three",
        rule: "At most three spheres mounted.",
        goal: 8.0,
        reward: "All mass ×2.",
    },
    VigilDef {
        id: "still",
        name: "The Still Hand",
        rule: "Only three Engages for the whole Night.",
        goal: 12.0,
        reward: "Tempo ×1.5.",
    },
    VigilDef {
        id: "long",
        name: "The Long Count",
        rule: "Every period must be at least 30.",
        goal: 14.0,
        reward: "+1 to the brightness used for Starlight.",
    },
    VigilDef {
        id: "fog",
        name: "Fog",
        rule: "No Ephemeris, no draft preview, no Harmonist. Tune by ear and eye.",
        goal: 12.0,
        reward: "Insight ×2.",
    },
    VigilDef {
        id: "strangers",
        name: "Strangers",
        rule: "No two periods may share a factor.",
        goal: 10.0,
        reward: "Resonances between two primes (3:2, 5:3, 7:5 …) gain 50% strength.",
    },
    VigilDef {
        id: "comet",
        name: "The Comet",
        rule: "Chimes pay only inside comet windows; comets come four times as often.",
        goal: 13.0,
        reward: "Comet multiplier ×2.",
    },
    VigilDef {
        id: "lead",
        name: "Lead",
        rule: "No mass upgrades.",
        goal: 9.0,
        reward: "Mass costs grow ×1.18 per level instead of ×1.20.",
    },
];

/// `VIGIL_BY_ID.get(id)`.
pub fn vigil_by_id(id: &str) -> Option<&'static VigilDef> {
    VIGILS.iter().find(|v| v.id == id)
}
