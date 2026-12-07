//! The game store's bookkeeping that needs no engine: toasts, and loading/writing the save with
//! rolling backups and a kept-aside damaged copy (src/app/game.svelte.ts).

use crate::saveguard::KeyValue;

pub struct SaveKeys {
    pub main: &'static str,
    pub writer: &'static str,
    pub damaged: &'static str,
    pub backups: [&'static str; 3],
}

pub const SAVE_KEYS: SaveKeys = SaveKeys {
    main: "brass-heavens/save",
    writer: "brass-heavens/writer",
    damaged: "brass-heavens/damaged",
    backups: [
        "brass-heavens/backup-1",
        "brass-heavens/backup-2",
        "brass-heavens/backup-3",
    ],
};

/// Storage that can also delete, and report a failed write (a full or blocked localStorage).
pub trait SaveStore: KeyValue {
    fn remove(&self, key: &str);
    fn try_set(&self, key: &str, value: &str) -> Result<(), String> {
        self.set(key, value);
        Ok(())
    }
}

/// Loads the save, else the newest backup that reads, else a new game. A save that would not
/// read is kept aside under `damaged`. The message, if any, is for the player.
pub fn load_save<S, E>(
    store: &impl KeyValue,
    deserialize: impl Fn(&str) -> Result<S, E>,
    new_game: impl FnOnce() -> S,
) -> (S, Option<String>) {
    let read = |k: &str| {
        store
            .get(k)
            .filter(|s| !s.is_empty())
            .and_then(|s| deserialize(&s).ok())
    };
    let main = store.get(SAVE_KEYS.main).filter(|s| !s.is_empty());
    if let Some(s) = read(SAVE_KEYS.main) {
        return (s, None);
    }
    for k in SAVE_KEYS.backups {
        if let Some(b) = read(k) {
            if let Some(m) = &main {
                store.set(SAVE_KEYS.damaged, m);
            }
            return (b, Some("Your save was damaged, so the newest backup was loaded. The damaged copy was kept aside.".into()));
        }
    }
    match main {
        Some(m) => {
            store.set(SAVE_KEYS.damaged, &m);
            (new_game(), Some("Your save could not be read and no backup worked, so a new orrery was started. The damaged copy was kept aside.".into()))
        }
        None => (new_game(), None),
    }
}

/// Writes the save; every eighth write (`count` 0, 8, 16 …) also rolls the backups.
pub fn write_save(store: &impl SaveStore, save: &str, count: u64) -> Result<(), String> {
    if count.is_multiple_of(8) {
        for i in (1..SAVE_KEYS.backups.len()).rev() {
            if let Some(prev) = store.get(SAVE_KEYS.backups[i - 1]) {
                store.try_set(SAVE_KEYS.backups[i], &prev)?;
            }
        }
        store.try_set(SAVE_KEYS.backups[0], save)?;
    }
    store.try_set(SAVE_KEYS.main, save)
}

/// A hard reset forgets the save and every backup.
pub fn clear_saves(store: &impl SaveStore) {
    store.remove(SAVE_KEYS.main);
    for k in SAVE_KEYS.backups {
        store.remove(k);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Discover,
    Level,
    Journal,
    Info,
    Vigil,
    Comet,
}

impl ToastKind {
    pub fn class(self) -> &'static str {
        match self {
            ToastKind::Discover => "discover",
            ToastKind::Level => "level",
            ToastKind::Journal => "journal",
            ToastKind::Info => "info",
            ToastKind::Vigil => "vigil",
            ToastKind::Comet => "comet",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    pub id: u64,
    /// `performance.now()` ms when it goes.
    pub until: f64,
    pub text: String,
    pub kind: ToastKind,
}

/// At most three toasts; a burst of journal pages is one toast.
#[derive(Clone, Debug)]
pub struct Toasts {
    pub list: Vec<Toast>,
    /// Keyboard focus is inside the toast region: nothing auto-dismisses.
    pub held: bool,
    /// A modal dialog is open: toasts wait instead of expiring unseen.
    pub suppressed: bool,
    next_id: u64,
    last_announce: f64,
    journal_burst: u32,
    last_journal: f64,
}

impl Default for Toasts {
    fn default() -> Self {
        Toasts {
            list: Vec::new(),
            held: false,
            suppressed: false,
            next_id: 1,
            last_announce: -1e9,
            journal_burst: 0,
            last_journal: -1e9,
        }
    }
}

impl Toasts {
    /// Adds a toast. Returns the text to announce to screen readers (at most one every ten seconds).
    pub fn toast(&mut self, text: &str, kind: ToastKind, now: f64) -> Option<String> {
        let life = if kind == ToastKind::Journal {
            9000.0
        } else {
            6000.0
        };
        let announce = (now - self.last_announce > 10_000.0).then(|| {
            self.last_announce = now;
            text.to_string()
        });
        if kind == ToastKind::Journal
            && now - self.last_journal < 3000.0
            && let Some(prev) = self.list.last_mut()
            && prev.kind == ToastKind::Journal
        {
            self.journal_burst += 1;
            self.last_journal = now;
            prev.until = now + life;
            prev.text = format!(
                "{} new journal pages. Open the Journal to read them.",
                self.journal_burst
            );
            return announce;
        }
        if kind == ToastKind::Journal {
            self.journal_burst = 1;
            self.last_journal = now;
        }
        if self.list.len() > 2 {
            self.list.drain(..self.list.len() - 2);
        }
        self.list.push(Toast {
            id: self.next_id,
            until: now + life,
            text: text.into(),
            kind,
        });
        self.next_id += 1;
        announce
    }

    /// Drops expired toasts. Returns whether the list changed.
    pub fn prune(&mut self, now: f64) -> bool {
        if self.list.is_empty() {
            return false;
        }
        if self.held || self.suppressed {
            // Keep them until focus leaves or the dialog closes, then give them two more seconds.
            for t in &mut self.list {
                t.until = t.until.max(now + 2000.0);
            }
            return false;
        }
        let n = self.list.len();
        self.list.retain(|t| t.until > now);
        self.list.len() != n
    }

    pub fn dismiss(&mut self, id: u64) {
        self.list.retain(|t| t.id != id);
    }
}
