//! Only one tab may run (and save) the game. A new tab says hello; a running tab answers, and the
//! newcomer stays passive until the player chooses to take over. This is the protocol only; the
//! browser glue posts the returned messages on a `BroadcastChannel` (same JSON as the TS game).

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum LockMsg {
    Hello { id: String },
    Here { id: String },
    Take { id: String },
}

impl LockMsg {
    fn id(&self) -> &str {
        match self {
            LockMsg::Hello { id } | LockMsg::Here { id } | LockMsg::Take { id } => id,
        }
    }
}

pub struct TabLock {
    id: String,
    active: bool,
    lost: u32,
}

impl TabLock {
    /// A new tab, active until told otherwise, and the hello to broadcast.
    pub fn open(id: &str) -> (Self, LockMsg) {
        (
            TabLock {
                id: id.into(),
                active: true,
                lost: 0,
            },
            LockMsg::Hello { id: id.into() },
        )
    }

    pub fn active(&self) -> bool {
        self.active
    }

    /// Times this tab has lost the game to another tab.
    pub fn lost_count(&self) -> u32 {
        self.lost
    }

    /// Handle a message from the channel; returns a reply to broadcast, if any.
    pub fn receive(&mut self, m: &LockMsg) -> Option<LockMsg> {
        if m.id() == self.id {
            return None;
        }
        match m {
            LockMsg::Hello { .. } if self.active => Some(LockMsg::Here {
                id: self.id.clone(),
            }),
            LockMsg::Hello { .. } => None,
            LockMsg::Here { .. } | LockMsg::Take { .. } => {
                if self.active {
                    self.active = false;
                    self.lost += 1;
                }
                None
            }
        }
    }

    /// Ask other tabs to stop; this tab becomes the active one. Broadcast the returned message.
    pub fn take(&mut self) -> LockMsg {
        self.active = true;
        LockMsg::Take {
            id: self.id.clone(),
        }
    }
}
