//! The running game (src/app/game.svelte.ts + playtest.svelte.ts): owns the state, runs the frame
//! loop, saves, guards against other tabs, pools crank presses, routes events, and records the
//! playtest. Panels read it through [`Store`], whose `view` signal ticks ten times a second.

use crate::audio::{Cycle, Music, Voice, audition_strikes};
use crate::browser::{self, BUILD, Local};
use crate::crank_governor::{CrankGovernor, GovernorOpts, GovernorStats, Press, SlipInfo};
use crate::format::{js_to_fixed, set_notation};
use crate::helpers::rate_log;
use crate::pacing::newly_reached;
use crate::playtest::{ErrorGate, FLUSH_EVERY_MS, GameView, METRIC_EVERY_MS, Playtest, jnum};
use crate::saveguard::{KeyValue, SaveGuard};
use crate::store::{SAVE_KEYS, SaveStore, ToastKind, Toasts, clear_saves, load_save, write_save};
use crate::tablock::{LockMsg, TabLock};
use brass_engine::advance::{AdvanceOpts, AdvanceReport, advance_time, catch_up};
use brass_engine::automation::{
    auto_buy, auto_dawn_allowed, auto_engage_allowed, auto_harmonist_allowed, comet_catch,
};
use brass_engine::cache::invalidate;
use brass_engine::commands::{Command, apply_command};
use brass_engine::content::economy::econ;
use brass_engine::derived::{has, period, tempo};
use brass_engine::harmonist::{Goal, build_search_input, tuning_signature};
use brass_engine::jsmath::{to_int32, to_uint32};
use brass_engine::live::live;
use brass_engine::prestige::{can_dawn, dawn_gain, night_share};
use brass_engine::save::{deserialize, export_string, import_string, serialize};
use brass_engine::state::{GameEvent, GameState, new_game};
use leptos::prelude::*;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::JsCast;

/// Where the admin page leaves a save for `/?sandbox` to open (same origin, so localStorage is shared).
pub const SANDBOX_KEY: &str = "brass-heavens/sandbox";
const AUTOSAVE_MS: f64 = 15_000.0;
const UI_MS: f64 = 100.0;
const OFFLINE_GAP_SEC: f64 = 60.0;

/// Who issued a command: the player, or automation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Src {
    Player,
    Auto,
}

impl Src {
    fn as_str(self) -> &'static str {
        match self {
            Src::Player => "player",
            Src::Auto => "auto",
        }
    }
}

/// What happened while the page was away.
#[derive(Clone, Debug, PartialEq)]
pub struct Almanac {
    pub rep: AdvanceReport,
    pub away_sec: f64,
    pub capped: bool,
}

impl GameView for GameState {
    fn gt(&self) -> f64 {
        self.clock
    }
    fn play_seconds(&self) -> f64 {
        self.stats.play_seconds
    }
    fn night(&self) -> f64 {
        self.night
    }
    fn age(&self) -> f64 {
        self.age
    }
    fn export(&self) -> String {
        export_string(self)
    }
}

/// The JSON of an event as the TypeScript game recorded it (`{t, ...}`).
pub fn event_json(e: &GameEvent) -> Value {
    let mut v = match e {
        GameEvent::Discover { key } => json!({ "key": key }),
        GameEvent::Level { key, level } => json!({ "key": key, "level": jnum(*level) }),
        GameEvent::Gc { hall, log } => json!({ "hall": hall, "log": log }),
        GameEvent::Syzygy { halls, log } => json!({ "halls": halls, "log": log }),
        GameEvent::Comet { caught } => json!({ "caught": caught }),
        GameEvent::Journal { id } | GameEvent::Vigil { id } => json!({ "id": id }),
        GameEvent::DawnOpen | GameEvent::Ended => json!({}),
    };
    let mut m = serde_json::Map::new();
    m.insert("t".into(), e.tag().into());
    if let Value::Object(rest) = v.take() {
        m.extend(rest);
    }
    Value::Object(m)
}

fn random_seed() -> f64 {
    to_uint32(js_sys::Math::random() * 4_294_967_296.0) as f64
}

/// The signals panels read. Cheap to copy; provided as context by the app.
#[derive(Clone, Copy)]
pub struct Store {
    /// Ticks when the state should be re-read (ten times a second, and after every command).
    pub view: RwSignal<u64>,
    pub almanac: RwSignal<Option<Almanac>>,
    pub toasts: RwSignal<Toasts>,
    pub other_tab: RwSignal<bool>,
    pub harmonist_busy: RwSignal<bool>,
    /// The Hall shown in the Workbench and orrery.
    pub hall: RwSignal<usize>,
    /// A note about the save, shown in a dialog.
    pub message: RwSignal<Option<String>>,
    /// Playtest: the notice was answered; sending is on; the player's chosen name.
    pub notice_seen: RwSignal<bool>,
    pub sending: RwSignal<bool>,
    pub player_name: RwSignal<String>,
    pub sandbox: bool,
}

struct Game {
    s: GameState,
    /// Bumped whenever `s` is replaced (import, reset, take over): the recorder snapshots it.
    generation: u64,
    seen_gen: u64,
    sandbox: bool,
    guard: SaveGuard<Local>,
    gov: CrankGovernor,
    slips: Rc<RefCell<Vec<SlipInfo>>>,
    untrusted_flagged: bool,
    last_ui: f64,
    last_save: f64,
    last_auto: f64,
    last_wall: f64,
    harmony_sig: String,
    save_count: u64,
    error_shown: bool,
    errors: ErrorGate,
    pt: Playtest<Local>,
    recording: bool,
    frames: u32,
    last_crank: GovernorStats,
    music: Music,
    lock: Option<(TabLock, web_sys::BroadcastChannel)>,
}

type Listener = Rc<dyn Fn(&GameEvent)>;

thread_local! {
    static GAME: RefCell<Option<Game>> = const { RefCell::new(None) };
    static LISTENERS: RefCell<Vec<Listener>> = const { RefCell::new(Vec::new()) };
    /// A failure stopped the game in the middle of a step (release builds abort on panic, so the
    /// borrow stays held). Nothing reads, runs or saves the game after that.
    static CRASHED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The failure that stopped the game, kept so the next page load can report it to the playtest.
const CRASH_KEY: &str = "brass-heavens/crash";

/// The game stopped after a failure; see [`Store::crash`].
pub fn crashed() -> bool {
    CRASHED.with(|c| c.get())
}

/// The game is not in the middle of a step (no borrow is held).
fn game_free() -> bool {
    GAME.with(|g| g.try_borrow_mut().is_ok())
}

fn with<R>(f: impl FnOnce(&Game) -> R) -> R {
    GAME.with(|g| f(g.borrow().as_ref().expect("game started")))
}

fn with_mut<R>(f: impl FnOnce(&mut Game) -> R) -> R {
    GAME.with(|g| f(g.borrow_mut().as_mut().expect("game started")))
}

fn load() -> (GameState, Option<String>) {
    load_save(&Local, deserialize, || new_game(random_seed()))
}

fn load_sandbox() -> (GameState, Option<String>) {
    use crate::saveguard::KeyValue;
    match import_string(&Local.get(SANDBOX_KEY).unwrap_or_default()) {
        Ok(mut s) => {
            s.saved_at = 0.0;
            (s, None)
        }
        Err(_) => (
            new_game(1.0),
            Some("The sandbox save could not be read, so a new orrery was started.".into()),
        ),
    }
}

impl Store {
    /// Loads the save (or the sandbox copy) and makes the store. Call [`Store::start`] after mounting.
    pub fn new() -> Store {
        let sandbox = browser::sandbox();
        let (s, recovered) = if sandbox { load_sandbox() } else { load() };
        set_notation(s.settings.notation);
        let slips: Rc<RefCell<Vec<SlipInfo>>> = Rc::default();
        let sink = slips.clone();
        let gov = CrankGovernor::new(GovernorOpts {
            on_slip: Some(Box::new(move |x| sink.borrow_mut().push(x))),
            ..GovernorOpts::default()
        });
        let mut guard = SaveGuard::new(Local, SAVE_KEYS.writer, &browser::rid());
        guard.claim();
        let pt = Playtest::new(Local, sandbox, &mut browser::rid);
        let store = Store {
            view: RwSignal::new(0),
            almanac: RwSignal::new(None),
            toasts: RwSignal::new(Toasts::default()),
            other_tab: RwSignal::new(false),
            harmonist_busy: RwSignal::new(false),
            hall: RwSignal::new(0),
            message: RwSignal::new(recovered),
            notice_seen: RwSignal::new(pt.notice_seen),
            sending: RwSignal::new(pt.enabled),
            player_name: RwSignal::new(pt.name.clone()),
            sandbox,
        };
        let last_crank = gov.stats();
        GAME.with(|g| {
            *g.borrow_mut() = Some(Game {
                s,
                generation: 0,
                seen_gen: 0,
                sandbox,
                guard,
                gov,
                slips,
                untrusted_flagged: false,
                last_ui: 0.0,
                last_save: 0.0,
                last_auto: 0.0,
                last_wall: browser::now(),
                harmony_sig: String::new(),
                save_count: 0,
                error_shown: false,
                errors: ErrorGate::default(),
                pt,
                recording: false,
                frames: 0,
                last_crank,
                music: Music::default(),
                lock: None,
            })
        });
        store
    }

    // ---- Reading -------------------------------------------------------------------------------

    /// Read the state, re-running when the view ticks.
    pub fn read<R>(&self, f: impl FnOnce(&GameState) -> R) -> R {
        self.view.track();
        with(|g| f(&g.s))
    }

    /// Read the state without subscribing.
    pub fn peek<R>(&self, f: impl FnOnce(&GameState) -> R) -> R {
        with(|g| f(&g.s))
    }

    pub fn bump(&self) {
        self.view.update(|n| *n += 1);
    }

    /// Listen to game events (render flashes, sounds); for the life of the page.
    pub fn on_event(&self, f: impl Fn(&GameEvent) + 'static) {
        LISTENERS.with(|l| l.borrow_mut().push(Rc::new(f)));
    }

    // ---- Acting --------------------------------------------------------------------------------

    /// Apply a command, record it, and refresh. Returns whether it took effect.
    pub fn cmd(&self, c: Command, src: Src) -> bool {
        let (ok, events) = with_mut(|g| {
            let ok = apply_command(&mut g.s, &c);
            if ok {
                g.record_command(&c, src);
            }
            (ok, g.take_events())
        });
        self.dispatch(events);
        self.bump();
        ok
    }

    /// A non-gameplay change (settings), then refresh.
    pub fn act<R>(&self, f: impl FnOnce(&mut GameState) -> R) -> R {
        let (r, events) = with_mut(|g| {
            let r = f(&mut g.s);
            invalidate(&mut g.s);
            set_notation(g.s.settings.notation);
            (r, g.take_events())
        });
        self.dispatch(events);
        self.bump();
        r
    }

    pub fn toast(&self, text: &str, kind: ToastKind) {
        let now = browser::perf_now();
        let mut say = None;
        self.toasts.update(|t| say = t.toast(text, kind, now));
        if let Some(s) = say {
            crate::ui::announce(&s);
        }
    }

    /// A press of the Crank button; turns are applied at the next frame as one batched command.
    pub fn crank_press(&self, time_stamp: f64, trusted: bool) {
        if self.other_tab.get_untracked() {
            return;
        }
        let (flag_scripted, slips) = with_mut(|g| {
            let ts = if time_stamp > 0.0 {
                time_stamp
            } else {
                browser::perf_now()
            };
            let ignored = g.gov.press(ts, trusted) == Press::Ignored;
            let first = ignored && !g.untrusted_flagged;
            if first {
                g.untrusted_flagged = true;
            }
            (first, std::mem::take(&mut *g.slips.borrow_mut()))
        });
        if flag_scripted {
            self.flag("scripted clicks", json!({}));
        }
        for x in slips {
            self.toast(
                "The crank slips. It catches again in a few seconds.",
                ToastKind::Info,
            );
            let cv: f64 = js_to_fixed(x.cv, 4).parse().unwrap_or(0.0);
            self.flag("crank slip", json!({ "cv": jnum(cv), "meanMs": jnum(brass_engine::decimal::js_round(x.mean_ms)) }));
        }
    }

    /// Whether the crank is slipping (machine-like presses were seen).
    pub fn crank_slipping(&self) -> bool {
        with(|g| g.gov.slipping(browser::perf_now()))
    }

    /// Suspicious input, for the playtest record.
    pub fn flag(&self, what: &str, data: Value) {
        with_mut(|g| {
            let mut m = serde_json::Map::new();
            m.insert("what".into(), what.into());
            if let Value::Object(rest) = data {
                m.extend(rest);
            }
            let gt = g.s.clock;
            if g.recording {
                g.pt.record("flag", Value::Object(m), gt, browser::now());
            }
        });
    }

    /// An error somewhere in the game: recorded, and the player told once.
    pub fn report_error(&self, msg: &str, stack: &str, place: &str) {
        if crashed() {
            return;
        }
        if !game_free() {
            return self.crash(msg, place);
        }
        let first = with_mut(|g| {
            let gt = g.s.clock;
            if g.recording && g.errors.admit(msg) {
                g.pt.error(place, msg, stack, BUILD, browser::now(), gt);
            }
            !std::mem::replace(&mut g.error_shown, true)
        });
        if first {
            self.toast("Something went wrong, but the orrery kept running. If it misbehaves, reload the page.", ToastKind::Info);
        }
    }

    /// A failure left the game part-way through a step, so it cannot safely run or be saved again.
    /// Stop, keep the failure for the next load to report, and ask the player to reload: they carry
    /// on from the last save. Uses only the DOM, as the game state and its views are unusable.
    pub fn crash(&self, msg: &str, place: &str) {
        if CRASHED.with(|c| c.replace(true)) {
            return;
        }
        let rec = json!({ "where": place, "msg": msg, "build": BUILD });
        KeyValue::set(&Local, CRASH_KEY, &rec.to_string());
        show_crash();
    }

    /// A UI moment for the playtest record (`{what, ...data}`).
    pub fn ui(&self, what: &str, data: Value) {
        with_mut(|g| {
            let now = browser::now();
            g.pt.ui(what, data, now, &g.s);
        });
    }

    pub fn save(&self) {
        if self.other_tab.get_untracked() || crashed() {
            return;
        }
        let r = with_mut(|g| g.save());
        match r {
            Save::Ok => {}
            Save::Stale => self.go_stale(),
            Save::Failed(m) => self
                .message
                .set(Some(format!("The game could not be saved: {m}"))),
        }
    }

    pub fn export_save(&self) -> String {
        self.save();
        with(|g| export_string(&g.s))
    }

    /// Replace the game with an imported save. Leaves the game untouched if the text is bad.
    pub fn import_save(&self, text: &str) -> Result<(), String> {
        let s = import_string(text).map_err(|e| e.0)?;
        with_mut(|g| {
            set_notation(s.settings.notation);
            g.s = s;
            g.generation += 1;
        });
        self.save();
        self.bump();
        Ok(())
    }

    pub fn hard_reset(&self) {
        with_mut(|g| {
            g.s = new_game(random_seed());
            g.generation += 1;
            if !g.sandbox {
                clear_saves(&Local);
            }
        });
        self.save();
        self.bump();
    }

    pub fn dismiss_almanac(&self) {
        self.almanac.set(None);
    }

    /// This tab takes the game back from another tab.
    pub fn take_over(&self) {
        with_mut(|g| {
            if let Some((lock, ch)) = &mut g.lock {
                post(ch, &lock.take());
            }
        });
        let store = *self;
        set_timeout(
            move || {
                let (recovered, gap) = with_mut(|g| {
                    let (s, recovered) = load();
                    g.s = s;
                    g.generation += 1;
                    g.guard.claim();
                    g.last_wall = browser::now();
                    (recovered, (browser::now() - g.s.saved_at) / 1000.0)
                });
                if recovered.is_some() {
                    store.message.set(recovered);
                }
                store.other_tab.set(false);
                if gap > 5.0 {
                    store.catch_up(gap);
                }
                store.bump();
            },
            std::time::Duration::from_millis(200),
        );
    }

    // ---- Sound ---------------------------------------------------------------------------------

    /// Starts audio (must run from a user gesture) at the saved volume.
    pub fn enable_music(&self) {
        with_mut(|g| {
            g.music.enable();
            g.music.set(g.s.settings.volume, g.s.settings.muted);
        });
    }

    /// Restarts the music if the browser paused it (see [`crate::audio::Music::revive`]).
    pub fn revive_music(&self) {
        with_mut(|g| g.music.revive());
    }

    /// Rings the current Hall's draft: `Some(i)` right after sphere `i`'s period changed (it leads,
    /// even if it is not mounted in the draft), `None` for the whole draft (Listen).
    pub fn audition(&self, changed: Option<usize>) {
        let h = self.hall.get_untracked();
        with_mut(|g| {
            let mut periods = Vec::new();
            let mut lead = None;
            for (i, sp) in g.s.halls[h].spheres.iter().enumerate() {
                if sp.owned && (sp.draft_mounted || changed == Some(i)) {
                    if changed == Some(i) {
                        lead = Some(periods.len());
                    }
                    periods.push(period(&sp.draft_gears));
                }
            }
            if changed.is_some() && lead.is_none() {
                return;
            }
            // The music is tuned to its slowest sphere across every Hall.
            let tuned_to = (live(&g.s).halls.iter())
                .filter(|x| x.hall != h)
                .flat_map(|x| x.c.periods.iter().copied())
                .fold(0.0, f64::max);
            g.music
                .audition(&audition_strikes(&periods, lead, tuned_to));
        });
    }

    pub fn apply_volume(&self) {
        with_mut(|g| g.music.set(g.s.settings.volume, g.s.settings.muted));
    }

    // ---- Harmonist -----------------------------------------------------------------------------

    /// Ask the Harmonist for every owned Hall (or one); optionally engage at the next Grand Conjunction.
    pub fn harmonize(
        &self,
        budget: f64,
        goal: Goal,
        max_cycle_sec: f64,
        auto_engage: bool,
        only_hall: Option<usize>,
    ) {
        let store = *self;
        store.harmonist_busy.set(true);
        leptos::task::spawn_local(async move {
            if let Err(e) = store
                .harmonize_all(budget, goal, max_cycle_sec, auto_engage, only_hall)
                .await
            {
                store.toast(&e, ToastKind::Info);
                store.report_error(&e, "", "harmonist");
            }
            store.harmonist_busy.set(false);
            store.bump();
        });
    }

    async fn harmonize_all(
        &self,
        budget: f64,
        goal: Goal,
        max_cycle_sec: f64,
        auto_engage: bool,
        only_hall: Option<usize>,
    ) -> Result<(), String> {
        let store = *self;
        {
            let halls: Vec<usize> = store.peek(|s| {
                (0..s.halls.len())
                    .filter(|&i| s.halls[i].owned && only_hall.is_none_or(|h| h == i))
                    .collect()
            });
            for h in halls {
                let (inp, seed) = store.peek(|s| {
                    let seed =
                        to_uint32((to_int32(s.seed) ^ to_int32(s.night * 131.0 + h as f64)) as f64)
                            as f64;
                    (build_search_input(s, h, goal.clone(), max_cycle_sec), seed)
                });
                if inp.log_masses.is_empty() {
                    continue;
                }
                let r = crate::harmonist_client::search(inp.clone(), budget, seed).await?;
                if r.score > f64::NEG_INFINITY && r.periods.len() == inp.log_masses.len() {
                    let src = if auto_engage { Src::Auto } else { Src::Player };
                    store.cmd(
                        Command::ApplyPeriods {
                            h,
                            idx: inp.sphere_idx.clone().unwrap_or_default(),
                            periods: r.periods,
                        },
                        src,
                    );
                }
            }
            if auto_engage {
                store.cmd(Command::QueueEngage { on: true }, Src::Auto);
            }
        }
        Ok(())
    }

    // ---- Playtest ------------------------------------------------------------------------------

    /// The player answered the playtest notice.
    pub fn acknowledge(&self, record: bool) {
        let forget = with_mut(|g| {
            let now = browser::now();
            g.pt.acknowledge(record, now, &g.s)
        });
        self.sync_playtest();
        if forget.is_some() {
            self.forget_remote();
        } else {
            self.flush();
        }
    }

    pub fn set_sending(&self, on: bool) {
        with_mut(|g| {
            let now = browser::now();
            g.pt.set_enabled(on, now, &g.s);
        });
        self.sync_playtest();
    }

    pub fn set_player_name(&self, name: &str) {
        with_mut(|g| g.pt.set_name(name));
        self.sync_playtest();
    }

    /// Ask the server to delete everything recorded for this player, and stop recording.
    /// Returns whether the server confirmed.
    pub async fn forget(&self) -> bool {
        with_mut(|g| {
            let now = browser::now();
            let _ = g.pt.begin_forget(now, &g.s);
        });
        self.sync_playtest();
        self.finish_forget().await
    }

    fn forget_remote(&self) {
        let store = *self;
        leptos::task::spawn_local(async move {
            store.finish_forget().await;
        });
    }

    async fn finish_forget(&self) -> bool {
        // An upload already on its way must not land after the delete.
        while with(|g| g.pt.rec.sending()) {
            gloo_timers::future::TimeoutFuture::new(50).await;
        }
        let old = with_mut(|g| g.pt.rotate_ids(&mut browser::rid));
        let body = json!({ "player": old }).to_string();
        (200..300).contains(&browser::post_json("/api/forget", &body, false).await)
    }

    fn sync_playtest(&self) {
        let (seen, on, name) = with(|g| (g.pt.notice_seen, g.pt.enabled, g.pt.name.clone()));
        self.notice_seen.set(seen);
        self.sending.set(on);
        self.player_name.set(name);
    }

    /// Send what is queued, if the player agreed and a batch is due.
    fn flush(&self) {
        let batch = with_mut(|g| {
            g.pt.begin_flush(browser::now(), BUILD, Some(browser::device()))
        });
        let Some(b) = batch else { return };
        let store = *self;
        leptos::task::spawn_local(async move {
            let keepalive = b.body.len() < 60_000;
            let ok = send_batch(b.body, keepalive).await;
            with_mut(|g| g.pt.end_flush(browser::now(), b.taken, ok));
            store.sync_playtest();
        });
    }

    // ---- Running -------------------------------------------------------------------------------

    /// Start the clock, the tab lock, the page listeners, and (outside a sandbox) the recorder.
    pub fn start(&self) {
        let store = *self;
        let sandbox = self.sandbox;
        if !sandbox {
            self.open_tab_lock();
        }
        if let Some(sm) = Some(browser::window().navigator().storage()) {
            let _ = sm.persist();
        }
        let gap = with(|g| {
            if g.s.saved_at > 0.0 {
                (browser::now() - g.s.saved_at) / 1000.0
            } else {
                0.0
            }
        });
        if gap > 5.0 {
            // The catch-up's events stay in the state: the first frame shows them and, recording
            // having started by then (below), records them.
            let almanac = with_mut(|g| g.catch_up(gap));
            if almanac.is_some() {
                self.almanac.set(almanac);
            }
        }
        with_mut(|g| g.last_wall = browser::now());
        browser::every_frame(move |now| {
            if crashed() {
                return false;
            }
            store.frame(now);
            true
        });
        let doc: web_sys::EventTarget = browser::document().into();
        let win: web_sys::EventTarget = browser::window().into();
        browser::listen::<web_sys::Event>(&doc, "visibilitychange", move |_| {
            if browser::hidden() {
                store.save();
            } else {
                store.check_stale();
            }
        });
        browser::listen::<web_sys::Event>(&win, "pageshow", move |_| store.check_stale());
        browser::listen::<web_sys::StorageEvent>(&win, "storage", move |e| {
            let key = e.key();
            if key.as_deref() == Some(SAVE_KEYS.writer) {
                store.check_stale();
            }
            let newv = e.new_value();
            with_mut(|g| g.pt.on_storage(key.as_deref(), newv.as_deref()));
            store.sync_playtest();
        });
        browser::listen::<web_sys::Event>(&win, "pagehide", move |_| store.save());
        browser::listen::<web_sys::ErrorEvent>(&win, "error", move |e| {
            store.report_error(&e.message(), "", "window")
        });
        browser::listen::<web_sys::PromiseRejectionEvent>(&win, "unhandledrejection", move |e| {
            store.report_error(&browser::error_message(&e.reason()), "", "promise")
        });
        if !sandbox {
            self.start_recording();
        }
    }

    fn open_tab_lock(&self) {
        let Ok(ch) = web_sys::BroadcastChannel::new("brass-heavens") else {
            return;
        };
        let (lock, hello) = TabLock::open(&browser::rid());
        post(&ch, &hello);
        let store = *self;
        let onmessage = wasm_bindgen::closure::Closure::<dyn FnMut(web_sys::MessageEvent)>::new(
            move |e: web_sys::MessageEvent| {
                let text = js_sys::JSON::stringify(&e.data())
                    .ok()
                    .and_then(|s| s.as_string())
                    .unwrap_or_default();
                let Ok(m) = serde_json::from_str::<LockMsg>(&text) else {
                    return;
                };
                let lost = with_mut(|g| {
                    let Some((lock, ch)) = &mut g.lock else {
                        return false;
                    };
                    let was = lock.active();
                    if let Some(reply) = lock.receive(&m) {
                        post(ch, &reply);
                    }
                    was && !lock.active()
                });
                if lost {
                    // Taken over: this tab was playing, so keep its progress. A "here" answers this
                    // tab's own hello: another tab is already playing and this one's copy is the
                    // stale one, which must not overwrite that tab's save.
                    if matches!(m, LockMsg::Take { .. }) {
                        store.save();
                    }
                    store.other_tab.set(true);
                }
            },
        );
        ch.set_onmessage(Some(onmessage.as_ref().unchecked_ref()));
        onmessage.forget();
        with_mut(|g| g.lock = Some((lock, ch)));
    }

    /// Another tab has saved since this one did: stop, and offer to take over.
    fn go_stale(&self) {
        self.other_tab.set(true);
    }

    fn check_stale(&self) {
        if !self.sandbox && !self.other_tab.get_untracked() && !with(|g| g.guard.can_write()) {
            self.go_stale();
        }
    }

    fn catch_up(&self, gap_sec: f64) {
        let (almanac, events) = with_mut(|g| {
            let a = g.catch_up(gap_sec);
            (a, g.take_events())
        });
        if almanac.is_some() {
            self.almanac.set(almanac);
        }
        self.dispatch(events);
    }

    fn frame(&self, now: f64) {
        if self.other_tab.get_untracked() {
            return;
        }
        enum Next {
            Stale,
            Ran {
                events: Vec<GameEvent>,
                almanac: Option<Almanac>,
                ui: bool,
                save: bool,
                auto: bool,
            },
        }
        let next = with_mut(|g| {
            g.frames += 1;
            let wall = browser::now();
            let dt = ((wall - g.last_wall) / 1000.0).max(0.0);
            g.last_wall = wall;
            if dt > 5.0 && !g.sandbox && !g.guard.can_write() {
                return Next::Stale;
            }
            g.flush_crank();
            let b0 = g.s.beat;
            let mut almanac = None;
            if dt > OFFLINE_GAP_SEC {
                almanac = g.catch_up(dt);
            } else if dt > 0.0 {
                let mut hook = auto_buy;
                advance_time(
                    &mut g.s,
                    dt,
                    AdvanceOpts {
                        on_segment: Some(&mut hook),
                        ..AdvanceOpts::default()
                    },
                );
            }
            if g.s.beat > b0 {
                g.play_music(b0, dt);
            }
            let auto = now - g.last_auto > 250.0;
            if auto {
                g.last_auto = now;
            }
            let ui = now - g.last_ui > UI_MS;
            if ui {
                g.last_ui = now;
            }
            let save = now - g.last_save > AUTOSAVE_MS;
            if save {
                g.last_save = now;
            }
            Next::Ran {
                events: g.take_events(),
                almanac,
                ui,
                save,
                auto,
            }
        });
        match next {
            Next::Stale => self.go_stale(),
            Next::Ran {
                events,
                almanac,
                ui,
                save,
                auto,
            } => {
                if almanac.is_some() {
                    self.almanac.set(almanac);
                }
                self.dispatch(events);
                if auto {
                    self.foreground();
                }
                let mut changed = false;
                self.toasts.update_untracked(|t| changed = t.prune(now));
                if changed {
                    self.toasts.notify();
                }
                if ui {
                    self.bump();
                }
                if save {
                    self.save();
                }
            }
        }
    }

    /// Automation that runs while the page is open.
    fn foreground(&self) {
        let (comet, dawn, harmonize) = with_mut(|g| {
            let comet = comet_catch(&mut g.s);
            if comet {
                g.record_command(&Command::Engage, Src::Auto);
            }
            let s = &g.s;
            // A Night shorter than its full length pays less than its share: wait it out.
            let dawn = auto_dawn_allowed(s)
                && can_dawn(s)
                && night_share(s) >= 1.0
                && dawn_gain(s) >= s.auto.dawn_min_starlight.max(1.0);
            let mut harmonize = None;
            if has(s, "a.harm3")
                && s.auto.harmonist
                && auto_harmonist_allowed(s)
                && !self.harmonist_busy.get_untracked()
            {
                let sig = tuning_signature(s);
                if sig != g.harmony_sig {
                    g.harmony_sig = sig;
                    harmonize = Some((Goal::from(s.auto.harmonist_goal), auto_engage_allowed(s)));
                }
            }
            (comet, dawn, harmonize)
        });
        if comet {
            self.bump();
        }
        if dawn {
            self.cmd(Command::Dawn, Src::Auto);
        }
        if let Some((goal, engage)) = harmonize {
            self.harmonize(econ().harmonist_budget[3], goal, 600.0, engage, None);
        }
    }

    /// Hand events to the recorder and the listeners, outside any borrow of the game.
    fn dispatch(&self, events: Vec<GameEvent>) {
        if events.is_empty() {
            return;
        }
        let listeners: Vec<Listener> = LISTENERS.with(|l| l.borrow().clone());
        for e in &events {
            for l in &listeners {
                l(e);
            }
        }
    }

    fn start_recording(&self) {
        let store = *self;
        with_mut(|g| {
            g.recording = true;
            let now = browser::now();
            let gt = g.s.clock;
            g.pt.record("session", json!({ "build": BUILD, "device": browser::device(), "referrer": browser::referrer_host() }), gt, now);
            g.pt.snapshot("session start", now, &g.s);
            g.milestones(true);
            g.seen_gen = g.generation;
            // The failure that stopped the previous page, if any.
            if let Some(text) = KeyValue::get(&Local, CRASH_KEY) {
                SaveStore::remove(&Local, CRASH_KEY);
                let v: Value = serde_json::from_str(&text).unwrap_or_default();
                let field = |k: &str| v[k].as_str().unwrap_or_default().to_string();
                let msg = format!(
                    "{} (stopped the game; build {})",
                    field("msg"),
                    field("build")
                );
                g.pt.error(&field("where"), &msg, "", BUILD, now, gt);
            }
        });
        browser::every(METRIC_EVERY_MS as i32, move || {
            if !crashed() {
                with_mut(|g| g.metric())
            }
        });
        browser::every(FLUSH_EVERY_MS as i32, move || {
            if crashed() {
                return;
            }
            with_mut(|g| {
                let now = browser::now();
                let replaced = g.generation != g.seen_gen;
                g.seen_gen = g.generation;
                g.pt.tick(now, &g.s, replaced);
                g.milestones(false);
            });
            store.flush();
        });
        let doc: web_sys::EventTarget = browser::document().into();
        let win: web_sys::EventTarget = browser::window().into();
        browser::listen::<web_sys::Event>(&doc, "visibilitychange", move |_| {
            let hidden = browser::hidden();
            with_mut(|g| {
                let now = browser::now();
                if hidden {
                    g.pt.end_run(now);
                    g.pt.ui("hidden", json!({}), now, &g.s);
                    g.pt.persist();
                } else {
                    g.pt.ui("visible", json!({}), now, &g.s);
                }
            });
            if hidden {
                store.flush();
            }
        });
        browser::listen::<web_sys::Event>(&win, "pagehide", move |_| {
            with_mut(|g| {
                g.pt.end_run(browser::now());
                g.pt.persist();
            });
        });
    }
}

impl Default for Store {
    fn default() -> Self {
        Store::new()
    }
}

enum Save {
    Ok,
    Stale,
    Failed(String),
}

impl Game {
    /// Run the time away (capped by the mainspring); an Almanac if it was long enough to report.
    fn catch_up(&mut self, gap_sec: f64) -> Option<Almanac> {
        let mut hook = auto_buy;
        let rep = catch_up(&mut self.s, gap_sec, Some(&mut hook));
        self.s.events.retain(|e| {
            matches!(
                e,
                GameEvent::Journal { .. }
                    | GameEvent::Ended
                    | GameEvent::DawnOpen
                    | GameEvent::Vigil { .. }
            )
        });
        (gap_sec >= OFFLINE_GAP_SEC && rep.seconds > 0.0).then(|| {
            let capped = rep.seconds < gap_sec - 1.0;
            Almanac {
                rep,
                away_sec: gap_sec,
                capped,
            }
        })
    }

    fn take_events(&mut self) -> Vec<GameEvent> {
        let events = std::mem::take(&mut self.s.events);
        if self.recording {
            let now = browser::now();
            let gt = self.s.clock;
            for e in &events {
                if !matches!(e, GameEvent::Gc { .. } | GameEvent::Syzygy { .. }) {
                    self.pt.record("ev", event_json(e), gt, now);
                }
            }
        }
        events
    }

    fn record_command(&mut self, c: &Command, src: Src) {
        if !self.recording {
            return;
        }
        let now = browser::now();
        let json = serde_json::to_value(c).unwrap_or(Value::Null);
        self.pt.command(json, src.as_str(), now, &self.s);
        self.milestones(false);
    }

    /// `late`: reached before recording began, so its time is unknown.
    fn milestones(&mut self, late: bool) {
        if !self.recording {
            return;
        }
        let now = browser::now();
        for id in newly_reached(&mut self.s) {
            let s = &self.s;
            let mut d = json!({ "id": id, "play": jnum(brass_engine::decimal::js_round(s.stats.play_seconds)), "night": jnum(s.night), "age": jnum(s.age) });
            if late {
                d["late"] = true.into();
            }
            let gt = s.clock;
            self.pt.record("milestone", d, gt, now);
        }
    }

    fn flush_crank(&mut self) {
        let n = self.gov.take();
        if n == 0 {
            return;
        }
        let b0 = self.s.stats.beats;
        apply_command(&mut self.s, &Command::Crank { n: Some(n as f64) });
        if self.recording {
            let moved = self.s.stats.beats - b0;
            let gt = self.s.clock;
            self.pt.crank(n, moved, browser::now(), gt);
        }
    }

    fn play_music(&mut self, b0: f64, dt: f64) {
        let lv = live(&self.s);
        let all: Vec<Voice> = lv
            .halls
            .iter()
            .flat_map(|h| {
                h.c.periods.iter().enumerate().map(move |(i, p)| Voice {
                    key: format!("{}:{}", h.hall, h.idx[i]),
                    p: *p,
                })
            })
            .collect();
        let cycles: Vec<Cycle> = lv
            .halls
            .iter()
            .map(|h| Cycle {
                full_l: h.c.full_l,
                n: h.c.n,
            })
            .collect();
        let t = tempo(&self.s);
        self.music.frame(&all, &cycles, b0, self.s.beat, dt, t);
    }

    fn save(&mut self) -> Save {
        if self.sandbox {
            return Save::Ok;
        }
        self.flush_crank(); // a press made just before the page closes still counts
        if !self.guard.can_write() {
            return Save::Stale;
        }
        // The time the state is at: the last frame's. A hidden tab gets no frames, so its state can
        // be behind the clock; the next load then catches up the difference instead of losing it.
        self.s.saved_at = self.last_wall;
        let text = serialize(&self.s);
        let count = self.save_count;
        self.save_count += 1;
        match write_save(&Local, &text, count) {
            Ok(()) => {
                self.guard.wrote();
                Save::Ok
            }
            Err(m) => Save::Failed(m),
        }
    }

    fn metric(&mut self) {
        let s = &self.s;
        let fps = f64::from(self.frames) / (METRIC_EVERY_MS / 1000.0);
        self.frames = 0;
        let fixed = |x: f64, d: usize| -> Value {
            js_to_fixed(x, d).parse::<f64>().map_or(Value::Null, jnum)
        };
        let now_stats = self.gov.stats();
        let d = GovernorStats {
            presses: now_stats.presses - self.last_crank.presses,
            accepted: now_stats.accepted - self.last_crank.accepted,
            dropped: now_stats.dropped - self.last_crank.dropped,
            ignored: now_stats.ignored - self.last_crank.ignored,
            slips: now_stats.slips - self.last_crank.slips,
        };
        self.last_crank = now_stats;
        let crank = (d.presses > 0).then(|| json!({ "presses": d.presses, "dropped": d.dropped, "ignored": d.ignored, "slips": d.slips }));
        let codex = brass_engine::resonance::all_res()
            .iter()
            .filter(|r| s.codex.get(&r.key).is_some_and(|x| x.discovered))
            .count();
        let mut m = json!({
            "lumen": fixed(s.lumen.log10(), 3),
            "rate": fixed(rate_log(s), 3),
            "tempo": fixed(tempo(s), 2),
            "night": jnum(s.night),
            "age": jnum(s.age),
            "bright": if s.brightest.is_finite() { fixed(s.brightest, 2) } else { Value::Null },
            "star": jnum(s.starlight),
            "starTotal": jnum(s.starlight_total),
            "pole": jnum(s.polestars),
            "codex": codex,
            "nodes": s.nodes.len(),
            "halls": s.halls.iter().filter(|h| h.owned).count(),
            "vigil": s.vigil,
            "play": jnum(brass_engine::decimal::js_round(s.stats.play_seconds)),
            "gcs": jnum(s.stats.gcs),
            "syzygies": jnum(s.stats.syzygies),
            "fps": jnum(brass_engine::decimal::js_round(fps)),
        });
        if let Some(c) = crank {
            m["crank"] = c;
        }
        m["hidden"] = browser::hidden().into();
        let gt = s.clock;
        self.pt.record("metric", m, gt, browser::now());
    }
}

fn post(ch: &web_sys::BroadcastChannel, m: &LockMsg) {
    if let Ok(text) = serde_json::to_string(m)
        && let Ok(v) = js_sys::JSON::parse(&text)
    {
        let _ = ch.post_message(&v);
    }
}

async fn send_batch(body: String, keepalive: bool) -> bool {
    let status = browser::post_json("/api/ingest", &body, keepalive).await;
    // A batch the server will never accept (bad, too large, or for a deleted player) is dropped.
    (200..300).contains(&status) || matches!(status, 400 | 410 | 413)
}

/// The alert shown when the game has stopped, built with the DOM alone. A modal dialog, so it sits
/// above any dialog already open and takes the focus.
fn show_crash() {
    use wasm_bindgen::JsCast;
    let doc = browser::document();
    let Some(body) = doc.body() else { return };
    let el = |tag: &str| doc.create_element(tag).ok();
    let (Some(dialog), Some(alert), Some(text), Some(button)) =
        (el("dialog"), el("div"), el("p"), el("button"))
    else {
        return;
    };
    let _ = dialog.set_attribute("class", "crash");
    let _ = dialog.set_attribute("aria-label", "The orrery stopped");
    let _ = alert.set_attribute("role", "alert");
    text.set_text_content(Some(
        "The orrery stopped after an error. Reload the page to carry on from your last save.",
    ));
    let _ = button.set_attribute("type", "button");
    button.set_text_content(Some("Reload"));
    let reload = wasm_bindgen::closure::Closure::<dyn FnMut()>::new(|| {
        let _ = browser::window().location().reload();
    });
    let _ = button.add_event_listener_with_callback("click", reload.as_ref().unchecked_ref());
    reload.forget();
    let _ = alert.append_child(&text);
    let _ = alert.append_child(&button);
    let _ = dialog.append_child(&alert);
    // Escape (or a phone's back gesture) must not dismiss it: the game behind it has stopped.
    let keep =
        wasm_bindgen::closure::Closure::<dyn FnMut(web_sys::Event)>::new(|e: web_sys::Event| {
            e.prevent_default()
        });
    let _ = dialog.add_event_listener_with_callback("cancel", keep.as_ref().unchecked_ref());
    keep.forget();
    let _ = body.append_child(&dialog);
    if let Ok(d) = dialog.dyn_into::<web_sys::HtmlDialogElement>() {
        let _ = d.show_modal();
    }
}
