//! Journal triggers (`src/engine/journalHooks.ts`).

use crate::content::journal::JOURNAL;
use crate::milestones::push_event;
use crate::state::{GameEvent, GameState};

/// Unlock journal pages whose trigger has come true.
pub fn check_journal(s: &mut GameState) {
    for p in JOURNAL {
        if s.journal.contains_key(p.id) {
            continue;
        }
        if (p.when)(s) {
            s.journal.insert(p.id, s.night);
            push_event(s, GameEvent::Journal { id: p.id.into() });
        }
    }
}
