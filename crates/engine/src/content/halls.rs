//! The four Halls.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HallDef {
    /// "brass" | "glass" | "jet" | "gold".
    pub id: &'static str,
    pub name: &'static str,
    pub rule: &'static str,
    /// Polestar cost (Brass is free).
    pub cost: f64,
    pub mounts: usize,
    pub no_two: bool,
    pub strength_bonus: Option<f64>,
    pub jet_only: bool,
    pub gc_mult: Option<f64>,
    pub mass_mult: Option<f64>,
    pub tint: &'static str,
}

pub const HALLS: &[HallDef] = &[
    HallDef {
        id: "brass",
        name: "Hall of Brass",
        rule: "The original orrery.",
        cost: 0.0,
        mounts: 10,
        no_two: false,
        strength_bonus: None,
        jet_only: false,
        gc_mult: None,
        mass_mult: None,
        tint: "#c9a45c",
    },
    HallDef {
        id: "glass",
        name: "Hall of Glass",
        rule: "No 2-gear. Resonances are 50% stronger here.",
        cost: 3.0,
        mounts: 10,
        no_two: true,
        strength_bonus: Some(0.5),
        jet_only: false,
        gc_mult: None,
        mass_mult: None,
        tint: "#9fd3e0",
    },
    HallDef {
        id: "jet",
        name: "Hall of Jet",
        rule: "Only the Grand Conjunction pays, and it pays ×10.",
        cost: 12.0,
        mounts: 10,
        no_two: false,
        strength_bonus: None,
        jet_only: true,
        gc_mult: Some(10.0),
        mass_mult: None,
        tint: "#8c8aa8",
    },
    HallDef {
        id: "gold",
        name: "Hall of Gold",
        rule: "Mass ×100, but only six spheres may be mounted.",
        cost: 40.0,
        mounts: 6,
        no_two: false,
        strength_bonus: None,
        jet_only: false,
        gc_mult: None,
        mass_mult: Some(100.0),
        tint: "#f0cf6a",
    },
];
