//! Guards the save against a stale tab. Every save stamps a marker "<tab>.<n>". A tab may write only
//! while the marker is still the one it last saw; if another tab has saved since, this tab is stale.

/// The bit of `localStorage` the guard needs (failures read as "absent" and writes are best effort).
pub trait KeyValue {
    fn get(&self, key: &str) -> Option<String>;
    fn set(&self, key: &str, value: &str);
}

pub struct SaveGuard<S: KeyValue> {
    store: S,
    key: String,
    tab: String,
    seen: Option<String>,
    n: u64,
}

impl<S: KeyValue> SaveGuard<S> {
    pub fn new(store: S, key: &str, tab: &str) -> Self {
        SaveGuard {
            store,
            key: key.into(),
            tab: tab.into(),
            seen: None,
            n: 0,
        }
    }

    /// Adopt the current save as ours (after loading it from storage).
    pub fn claim(&mut self) {
        self.seen = self.store.get(&self.key);
    }

    pub fn can_write(&self) -> bool {
        self.store.get(&self.key) == self.seen
    }

    /// Call right after writing the save.
    pub fn wrote(&mut self) {
        self.n += 1;
        let marker = format!("{}.{}", self.tab, self.n);
        self.store.set(&self.key, &marker);
        self.seen = Some(marker);
    }
}
