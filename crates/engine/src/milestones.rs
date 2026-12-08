//! Events and the checks that run after every time segment (`src/engine/milestones.ts`).

use crate::cache::invalidate;
use crate::content::vigils::vigil_by_id;
use crate::derived::{vigil_max_rank, vigil_rank};
use crate::journal_hooks::check_journal;
use crate::state::{GameEvent, GameState};

const MAX_EVENTS: usize = 400;

pub fn push_event(s: &mut GameState, e: GameEvent) {
    if s.events.len() < MAX_EVENTS {
        s.events.push(e);
    }
}

/// Runs after every time segment: grants the ranks of a kept Vigil, then the registered hooks. In TypeScript
/// the only hook is the journal check (`journalHooks.ts` registers it through `onSegment` when the
/// game imports it); here it is always on.
pub fn after_segment(s: &mut GameState) {
    if let Some(v) = s.vigil.clone()
        && !v.is_empty()
        && let Some(def) = vigil_by_id(&v)
    {
        // Every rank the brightest chord within the rule has reached, at once.
        let before = vigil_rank(s, &v);
        let max = vigil_max_rank();
        let mut rank = before;
        while rank < max && s.vigil_best >= def.goals[rank as usize] {
            rank += 1.0;
        }
        if rank > before {
            s.vigils_done.set(&v);
            if rank > 1.0 {
                s.vigil_ranks.insert(v.as_str(), rank);
            }
            push_event(s, GameEvent::Vigil { id: v });
            invalidate(s);
        }
    }
    check_journal(s);
}
