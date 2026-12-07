//! Recompilation bookkeeping (`src/engine/cache.ts`): a version counter per state, bumped whenever
//! anything that feeds compilation changes, and the compiled tuning kept for that version.

use crate::live::Live;
use crate::state::GameState;
use std::fmt;
use std::sync::{Arc, Mutex};

/// Lives inside [`GameState`]. Cloning gives an empty cache at version 0, as a new object has in
/// TypeScript; states compare equal whatever their caches hold.
#[derive(Default)]
pub struct LiveCache {
    version: u64,
    live: Mutex<Option<Arc<Live>>>,
}

impl LiveCache {
    pub(crate) fn get(&self) -> Option<Arc<Live>> {
        self.live.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub(crate) fn put(&self, l: Arc<Live>) {
        *self.live.lock().unwrap_or_else(|e| e.into_inner()) = Some(l);
    }
}

impl Clone for LiveCache {
    fn clone(&self) -> Self {
        LiveCache::default()
    }
}

impl PartialEq for LiveCache {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl fmt::Debug for LiveCache {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "LiveCache(v{})", self.version)
    }
}

pub fn invalidate(s: &mut GameState) {
    s.cache.version += 1;
    *s.cache.live.get_mut().unwrap_or_else(|e| e.into_inner()) = None;
}

pub fn version_of(s: &GameState) -> u64 {
    s.cache.version
}
