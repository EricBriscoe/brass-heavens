//! Axioms: permanent upgrades bought with Polestars.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AxiomDef {
    pub id: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    pub cost: f64,
}

pub const AXIOMS: &[AxiomDef] = &[
    AxiomDef {
        id: "p11",
        name: "Eleventh Wheel",
        desc: "Unlocks the 11-gear.",
        cost: 4.0,
    },
    AxiomDef {
        id: "p13",
        name: "Thirteenth Wheel",
        desc: "Unlocks the 13-gear.",
        cost: 10.0,
    },
    AxiomDef {
        id: "lim12",
        name: "Duodecad",
        desc: "Limit 12.",
        cost: 6.0,
    },
    AxiomDef {
        id: "lim16",
        name: "Sedecad",
        desc: "Limit 16: every resonance can sound.",
        cost: 15.0,
    },
    AxiomDef {
        id: "memory",
        name: "Memory of Light",
        desc: "Begin each Age with 10% of your best Age’s Starlight.",
        cost: 5.0,
    },
    AxiomDef {
        id: "sympathy",
        name: "Sympathetic Strings",
        desc: "Insight ×3 for resonances sounding in a Syzygy.",
        cost: 8.0,
    },
    AxiomDef {
        id: "perpetual",
        name: "Perpetual Motion",
        desc: "Offline progress up to 7 days.",
        cost: 8.0,
    },
    AxiomDef {
        id: "cartography",
        name: "Stellar Cartography",
        desc: "Firmament stars cost 25% less.",
        cost: 12.0,
    },
];

/// `AXIOMS.find((x) => x.id === id)`.
pub fn axiom_by_id(id: &str) -> Option<&'static AxiomDef> {
    AXIOMS.iter().find(|a| a.id == id)
}
