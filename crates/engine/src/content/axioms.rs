//! Axioms: permanent upgrades bought with Polestars (their prices are in the economy).

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AxiomDef {
    pub id: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
}

pub const AXIOMS: &[AxiomDef] = &[
    AxiomDef {
        id: "p11",
        name: "Eleventh Wheel",
        desc: "Unlocks the 11-gear.",
    },
    AxiomDef {
        id: "p13",
        name: "Thirteenth Wheel",
        desc: "Unlocks the 13-gear.",
    },
    AxiomDef {
        id: "lim12",
        name: "Duodecad",
        desc: "Limit 12.",
    },
    AxiomDef {
        id: "lim16",
        name: "Sedecad",
        desc: "Limit 16: every resonance can sound.",
    },
    AxiomDef {
        id: "memory",
        name: "Memory of Light",
        desc: "Begin each Age with 10% of your best Age’s Starlight.",
    },
    AxiomDef {
        id: "sympathy",
        name: "Sympathetic Strings",
        desc: "Insight ×1,000 for resonances sounding in a Syzygy.",
    },
    AxiomDef {
        id: "perpetual",
        name: "Perpetual Motion",
        desc: "Offline progress up to 7 days.",
    },
    AxiomDef {
        id: "cartography",
        name: "Stellar Cartography",
        desc: "Firmament stars cost 25% less, and the Zenith’s price grows ×2.5 a level instead of ×4.",
    },
];

/// `AXIOMS.find((x) => x.id === id)`.
pub fn axiom_by_id(id: &str) -> Option<&'static AxiomDef> {
    AXIOMS.iter().find(|a| a.id == id)
}
