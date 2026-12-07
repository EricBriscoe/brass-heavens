//! Pacing milestones (src/app/milestones.ts): when each is reached, for the playtest record.

use brass_engine::resonance::{all_res, resonances_at_limit};
use brass_engine::state::GameState;

fn found(s: &GameState, k: &str) -> bool {
    s.codex.get(k).is_some_and(|r| r.discovered)
}

pub struct Milestone {
    pub id: &'static str,
    pub when: fn(&GameState) -> bool,
}

/// In order, matching the balance bot's report (spec 6.1). Labels are in the dashboard.
pub const MILESTONES: [Milestone; 13] = [
    Milestone {
        id: "res1",
        when: |s| all_res().iter().any(|r| found(s, &r.key)),
    },
    Milestone {
        id: "prime3",
        when: |s| s.works.prime3 || s.nodes.truthy("g.third"),
    },
    Milestone {
        id: "limit4",
        when: |s| resonances_at_limit(4.0).iter().all(|r| found(s, &r.key)),
    },
    Milestone {
        id: "six",
        when: |s| s.halls[0].spheres.iter().filter(|x| x.owned).count() >= 6 || s.dawns > 0.0,
    },
    Milestone {
        id: "dawnOpen",
        when: |s| s.flags.truthy("dawnOpen"),
    },
    Milestone {
        id: "dawn1",
        when: |s| s.dawns >= 1.0,
    },
    Milestone {
        id: "fifth",
        when: |s| s.nodes.truthy("g.fifth") || s.precessions > 0.0,
    },
    Milestone {
        id: "vigils",
        when: |s| s.nodes.truthy("a.vigil"),
    },
    Milestone {
        id: "seventh",
        when: |s| s.nodes.truthy("g.seventh") || s.precessions > 0.0,
    },
    Milestone {
        id: "precess1",
        when: |s| s.precessions >= 1.0,
    },
    Milestone {
        id: "hall3",
        when: |s| s.halls.iter().filter(|h| h.owned).count() >= 3,
    },
    Milestone {
        id: "lim16",
        when: |s| s.axioms.truthy("lim16") && s.axioms.truthy("p11") && s.axioms.truthy("p13"),
    },
    Milestone {
        id: "ended",
        when: |s| s.ended,
    },
];

/// Milestones newly reached: marks each in `s.flags` (`m:<id>`) and returns their ids.
pub fn newly_reached(s: &mut GameState) -> Vec<&'static str> {
    let mut out = Vec::new();
    for m in &MILESTONES {
        let flag = format!("m:{}", m.id);
        if s.flags.truthy(&flag) || !(m.when)(s) {
            continue;
        }
        s.flags.set(&flag);
        out.push(m.id);
    }
    out
}
