//! The ten spheres of every Hall.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SphereDef {
    pub id: &'static str,
    pub name: &'static str,
    /// Planetary glyph, text presentation.
    pub glyph: &'static str,
    /// Lumen cost in the Hall of Brass.
    pub cost: f64,
    pub mass: f64,
    /// Firmament node that unlocks this sphere.
    pub node: Option<&'static str>,
    pub color: &'static str,
}

pub const SPHERES: &[SphereDef] = &[
    SphereDef {
        id: "copper",
        name: "Copper",
        glyph: "♀\u{fe0e}",
        cost: 0.0,
        mass: 1.0,
        node: None,
        color: "#d08a5a",
    },
    SphereDef {
        id: "tin",
        name: "Tin",
        glyph: "♃\u{fe0e}",
        cost: 100.0,
        mass: 3.0,
        node: None,
        color: "#b9c0c4",
    },
    SphereDef {
        id: "iron",
        name: "Iron",
        glyph: "♂\u{fe0e}",
        cost: 8000.0,
        mass: 10.0,
        node: None,
        color: "#9a6a58",
    },
    SphereDef {
        id: "lead",
        name: "Lead",
        glyph: "♄\u{fe0e}",
        cost: 1.5e6,
        mass: 40.0,
        node: None,
        color: "#8a8fa0",
    },
    SphereDef {
        id: "quicksilver",
        name: "Quicksilver",
        glyph: "☿\u{fe0e}",
        cost: 1.5e8,
        mass: 200.0,
        node: None,
        color: "#cfd8dc",
    },
    SphereDef {
        id: "silver",
        name: "Silver",
        glyph: "☽\u{fe0e}",
        cost: 2e10,
        mass: 1200.0,
        node: None,
        color: "#e8ecef",
    },
    SphereDef {
        id: "electrum",
        name: "Electrum",
        glyph: "♅\u{fe0e}",
        cost: 5e12,
        mass: 8000.0,
        node: Some("f.s7"),
        color: "#e6c86e",
    },
    SphereDef {
        id: "crystal",
        name: "Crystal",
        glyph: "♆\u{fe0e}",
        cost: 2e15,
        mass: 60000.0,
        node: Some("f.s8"),
        color: "#a8d8e8",
    },
    SphereDef {
        id: "lodestone",
        name: "Lodestone",
        glyph: "⚳\u{fe0e}",
        cost: 1e18,
        mass: 500000.0,
        node: Some("f.s9"),
        color: "#7c6f64",
    },
    SphereDef {
        id: "meteoric",
        name: "Meteoric Iron",
        glyph: "⚴\u{fe0e}",
        cost: 1e21,
        mass: 5e6,
        node: Some("f.s10"),
        color: "#b0a090",
    },
];
