//! The 79 resonances (`src/engine/resonance.ts`).

use crate::content::names::res_name;
use crate::decimal::js_number_to_string;
use crate::jsmath;
use crate::math::{gcd, largest_prime_factor};
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Clone, Debug, PartialEq)]
pub struct ResDef {
    pub key: String,
    pub a: f64,
    pub b: f64,
    /// Strength per mastery level (spec 5.4).
    pub tier: f64,
    /// Largest prime in a*b.
    pub prime: f64,
    pub name: String,
    pub index: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ratio {
    pub a: f64,
    pub b: f64,
    pub key: String,
}

/// The reduced ratio (a, b) with a > b; None for equal periods.
pub(crate) fn ratio_ab(p: f64, q: f64) -> Option<(f64, f64)> {
    if p == q {
        return None;
    }
    let g = gcd(p, q);
    Some((jsmath::max(p, q) / g, jsmath::min(p, q) / g))
}

/// Period ratio reduced to lowest terms with a > b; None for equal periods.
pub fn ratio_key(p: f64, q: f64) -> Option<Ratio> {
    ratio_ab(p, q).map(|(a, b)| Ratio {
        a,
        b,
        key: format!("{}:{}", js_number_to_string(a), js_number_to_string(b)),
    })
}

fn tier(prime: f64) -> f64 {
    match prime as u32 {
        2 | 3 => 0.5,
        5 => 0.75,
        7 => 1.0,
        11 => 1.25,
        13 => 1.5,
        _ => 0.5,
    }
}

struct Table {
    all: Vec<ResDef>,
    by_key: HashMap<String, usize>,
    /// Index by a * 17 + b for a, b <= 16.
    by_ab: [i16; 17 * 17],
}

fn table() -> &'static Table {
    static T: OnceLock<Table> = OnceLock::new();
    T.get_or_init(|| {
        let mut all = Vec::new();
        let mut by_ab = [-1i16; 17 * 17];
        for a in 2..=16u32 {
            for b in 1..a {
                if gcd(a as f64, b as f64) != 1.0 {
                    continue;
                }
                let prime = largest_prime_factor((a * b) as f64);
                let key = format!("{a}:{b}");
                let name = res_name(&key).map(str::to_string).unwrap_or(key.clone());
                by_ab[(a * 17 + b) as usize] = all.len() as i16;
                all.push(ResDef {
                    key,
                    a: a as f64,
                    b: b as f64,
                    prime,
                    tier: tier(prime),
                    name,
                    index: all.len(),
                });
            }
        }
        let by_key = all.iter().map(|r| (r.key.clone(), r.index)).collect();
        Table { all, by_key, by_ab }
    })
}

/// All 79 resonances that exist at Limit 16, ordered by a then b (`ALL_RES`).
pub fn all_res() -> &'static [ResDef] {
    &table().all
}

/// `RES_BY_KEY.get(key)`.
pub fn res_by_key(key: &str) -> Option<&'static ResDef> {
    let t = table();
    t.by_key.get(key).map(|&i| &t.all[i])
}

/// The resonance for a reduced ratio a:b, if it exists at Limit 16.
pub(crate) fn res_by_ab(a: f64, b: f64) -> Option<&'static ResDef> {
    if !(a <= 16.0 && b >= 1.0 && a.fract() == 0.0 && b.fract() == 0.0) {
        return None;
    }
    let t = table();
    let i = t.by_ab[(a as usize) * 17 + b as usize];
    (i >= 0).then(|| &t.all[i as usize])
}

pub fn resonances_at_limit(limit: f64) -> Vec<&'static ResDef> {
    all_res().iter().filter(|r| r.a <= limit).collect()
}

/// Mastery level from Insight (spec 5.4).
pub fn level_from_insight(insight: f64) -> f64 {
    1.0 + (jsmath::log(1.0 + insight / 100.0) / jsmath::log(4.0)).floor()
}

/// Insight needed to reach a level.
pub fn insight_for_level(level: f64) -> f64 {
    100.0 * (jsmath::pow(4.0, level - 1.0) - 1.0)
}
