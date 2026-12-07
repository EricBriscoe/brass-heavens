//! The milestone funnel: who reached each pacing milestone, and how long it took them.

use crate::api::MilestoneRow;
use std::collections::HashMap;

/// A pacing milestone as the dashboard shows it (the game decides when each is reached).
pub struct Pacing {
    pub id: &'static str,
    pub label: &'static str,
    /// Balance-bot time in minutes (a person is expected to take about twice as long).
    pub bot_min: Option<f64>,
    /// The design's target for a person (spec 6.1).
    pub target: &'static str,
}

/// In order, matching the balance bot's report (src/app/milestones.ts).
pub const PACING: [Pacing; 13] = [
    Pacing {
        id: "res1",
        label: "First resonance",
        bot_min: Some(2.0),
        target: "2–4 min",
    },
    Pacing {
        id: "prime3",
        label: "Gear cutter 3",
        bot_min: Some(4.0),
        target: "6–10 min",
    },
    Pacing {
        id: "limit4",
        label: "All five Limit-4 resonances",
        bot_min: Some(10.0),
        target: "15–25 min",
    },
    Pacing {
        id: "six",
        label: "Six spheres",
        bot_min: Some(49.0),
        target: "1.5–2 h",
    },
    Pacing {
        id: "dawnOpen",
        label: "Dawn opens",
        bot_min: Some(60.0),
        target: "—",
    },
    Pacing {
        id: "dawn1",
        label: "First Dawn taken",
        bot_min: None,
        target: "2–3 h",
    },
    Pacing {
        id: "fifth",
        label: "Prime 5 (Limit 6)",
        bot_min: Some(86.0),
        target: "Night 2",
    },
    Pacing {
        id: "vigils",
        label: "Vigils open",
        bot_min: Some(146.0),
        target: "~5 h",
    },
    Pacing {
        id: "seventh",
        label: "Prime 7 (Limit 8)",
        bot_min: Some(161.0),
        target: "~6 h",
    },
    Pacing {
        id: "precess1",
        label: "First Precession",
        bot_min: Some(347.0),
        target: "10–12 h",
    },
    Pacing {
        id: "hall3",
        label: "Third Hall",
        bot_min: Some(467.0),
        target: "~17 h",
    },
    Pacing {
        id: "lim16",
        label: "Limit 16 with primes 11 and 13",
        bot_min: Some(528.0),
        target: "~22 h",
    },
    Pacing {
        id: "ended",
        label: "The Great Chord",
        bot_min: Some(601.0),
        target: "25–30 h",
    },
];

#[derive(Clone, Debug, PartialEq)]
pub struct FunnelRow {
    pub id: &'static str,
    pub label: &'static str,
    pub target: &'static str,
    pub bot_min: Option<f64>,
    /// Players who reached it.
    pub reached: usize,
    pub share: f64,
    /// Median play minutes to reach it, over players whose time is known.
    pub median_min: Option<f64>,
}

fn median(mut xs: Vec<f64>) -> Option<f64> {
    if xs.is_empty() {
        return None;
    }
    xs.sort_by(f64::total_cmp);
    let m = xs.len() / 2;
    Some(if xs.len() % 2 == 1 {
        xs[m]
    } else {
        (xs[m - 1] + xs[m]) / 2.0
    })
}

#[derive(serde::Deserialize)]
struct Reached {
    id: Option<serde_json::Value>,
    play: Option<serde_json::Value>,
    late: Option<serde_json::Value>,
}

/// From 'milestone' records ({id, play, late?}); `late` ones were reached before recording began.
pub fn funnel(players: usize, rows: &[MilestoneRow]) -> Vec<FunnelRow> {
    let mut by: HashMap<String, HashMap<&str, (f64, bool)>> = HashMap::new();
    for r in rows {
        let Some(d) = r
            .data
            .as_deref()
            .and_then(|s| serde_json::from_str::<Reached>(s).ok())
        else {
            continue;
        };
        let Some(id) = d.id.as_ref().and_then(|v| v.as_str()) else {
            continue;
        };
        let play = d
            .play
            .as_ref()
            .and_then(|v| v.as_f64())
            .filter(|x| x.is_finite())
            .unwrap_or(0.0);
        let late = d
            .late
            .as_ref()
            .is_some_and(|v| v.as_bool().unwrap_or(false) || v.as_f64().is_some_and(|x| x != 0.0));
        by.entry(id.to_string())
            .or_default()
            .entry(&r.player_id)
            .or_insert((play, late));
    }
    PACING
        .iter()
        .map(|p| {
            let m = by.get(p.id);
            let reached = m.map_or(0, |m| m.len());
            let times: Vec<f64> = m
                .map(|m| {
                    m.values()
                        .filter(|(_, late)| !late)
                        .map(|(play, _)| *play)
                        .collect()
                })
                .unwrap_or_default();
            FunnelRow {
                id: p.id,
                label: p.label,
                target: p.target,
                bot_min: p.bot_min,
                reached,
                share: if players > 0 {
                    reached as f64 / players as f64
                } else {
                    0.0
                },
                median_min: median(times)
                    .map(|med| brass_engine::decimal::js_round(med / 60.0 * 10.0) / 10.0),
            }
        })
        .collect()
}
