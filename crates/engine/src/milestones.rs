//! Events and the checks that run after every time segment (`src/engine/milestones.ts`).

use crate::cache::invalidate;
use crate::content::vigils::vigil_by_id;
use crate::journal_hooks::check_journal;
use crate::state::{GameEvent, GameState};

const MAX_EVENTS: usize = 400;

pub fn push_event(s: &mut GameState, e: GameEvent) {
    if s.events.len() < MAX_EVENTS {
        s.events.push(e);
    }
}

/// Runs after every time segment: grants a kept Vigil, then the registered hooks. In TypeScript
/// the only hook is the journal check (`journalHooks.ts` registers it through `onSegment` when the
/// game imports it); here it is always on.
pub fn after_segment(s: &mut GameState) {
    if let Some(v) = s.vigil.clone()
        && !v.is_empty()
        && !s.vigils_done.truthy(&v)
        && let Some(def) = vigil_by_id(&v)
        && s.vigil_best >= def.goal
    {
        s.vigils_done.set(&v);
        push_event(s, GameEvent::Vigil { id: v });
        invalidate(s);
    }
    check_journal(s);
}
