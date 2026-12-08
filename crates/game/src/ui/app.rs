//! The page: top bar, workbench, orrery, side panels in tabs, the ephemeris, prompts and dialogs
//! (port of src/app/App.svelte).

use super::modal::Modal;
use super::panels::*;
use super::toasts::ToastList;
use super::{Confirm, ConfirmReq, announce};
use crate::browser;
use crate::format::{fmt, fmt_l, fmt_time};
use crate::game::{Src, Store};
use crate::helpers::apply_settings_dom;
use crate::store::ToastKind;
use brass_engine::commands::Command;
use brass_engine::content::economy::econ;
use brass_engine::content::journal::JOURNAL;
use brass_engine::content::vigils::vigil_by_id;
use brass_engine::decimal::js_number_to_string;
use brass_engine::derived::vigil_rank;
use brass_engine::prestige::{can_dawn, dawn_gain, dawn_rate, night_share};
use brass_engine::resonance::res_by_key;
use brass_engine::state::GameEvent;
use leptos::prelude::*;
use serde_json::json;
use std::cell::Cell;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tab {
    Bench,
    Works,
    Codex,
    Firmament,
    Vigils,
    Halls,
    Journal,
    Stats,
}

impl Tab {
    fn id(self) -> &'static str {
        match self {
            Tab::Bench => "bench",
            Tab::Works => "works",
            Tab::Codex => "codex",
            Tab::Firmament => "firmament",
            Tab::Vigils => "vigils",
            Tab::Halls => "halls",
            Tab::Journal => "journal",
            Tab::Stats => "stats",
        }
    }
}

#[component]
pub fn App() -> impl IntoView {
    let g = expect_context::<Store>();
    let confirm = Confirm(RwSignal::new_local(None));
    provide_context(confirm);

    let narrow = RwSignal::new(browser::media("(max-width: 1100px)"));
    let tab = RwSignal::new(Tab::Works);
    let settings_open = RwSignal::new(false);
    let dawn_open = RwSignal::new(false);
    let ending_open = RwSignal::new(false);
    let dawning = RwSignal::new(false);

    let intro = Memo::new(move |_| {
        g.read(|s| !s.works.mainspring && s.dawns == 0.0 && s.precessions == 0.0)
    });
    let unread = Memo::new(move |_| {
        g.read(|s| {
            JOURNAL
                .iter()
                .filter(|p| s.journal.get(p.id).is_some())
                .count() as f64
                - s.journal_seen
        })
    });
    let tabs = Memo::new(move |_| {
        let intro = intro.get();
        let (fir, vig, halls) = g.read(|s| {
            (
                s.starlight_total > 0.0 || s.dawns > 0.0 || s.precessions > 0.0,
                s.nodes.truthy("a.vigil"),
                s.nodes.truthy("a.pole") || s.precessions > 0.0,
            )
        });
        let mut t: Vec<(Tab, &'static str)> = Vec::new();
        if narrow.get() && !intro {
            t.push((Tab::Bench, "Workbench"));
        }
        t.push((Tab::Works, "Works"));
        if !intro {
            t.push((Tab::Codex, "Codex"));
        }
        if fir {
            t.push((Tab::Firmament, "Firmament"));
        }
        if vig {
            t.push((Tab::Vigils, "Vigils"));
        }
        if halls {
            t.push((Tab::Halls, "Halls"));
        }
        t.push((Tab::Journal, "Journal"));
        if !intro {
            t.push((Tab::Stats, "Stats"));
        }
        t
    });
    let modal_open = Signal::derive(move || {
        settings_open.get()
            || dawn_open.get()
            || ending_open.get()
            || confirm.0.with(Option::is_some)
            || g.almanac.with(Option::is_some)
            || g.other_tab.get()
            || g.message.with(Option::is_some)
    });

    Effect::new(move |_| {
        let t = tabs.get();
        if !t.iter().any(|(id, _)| *id == tab.get()) {
            tab.set(t[0].0);
        }
    });
    Effect::new(move |_| {
        let h = g.hall.get();
        if !g.read(|s| s.halls.get(h).is_some_and(|x| x.owned)) {
            g.hall.set(0);
        }
    });

    let take_dawn = move || {
        let gain = g.peek(dawn_gain);
        if g.cmd(Command::Dawn, Src::Player) {
            dawning.set(true);
            set_timeout(
                move || dawning.set(false),
                std::time::Duration::from_millis(2600),
            );
            g.toast(
                &format!("Dawn: +{} Starlight", fmt(gain)),
                ToastKind::Discover,
            );
            announce(&format!(
                "Dawn taken. {} Starlight.",
                brass_engine::decimal::js_number_to_string(gain)
            ));
        }
        dawn_open.set(false);
    };
    let sound_choice = move |on: bool| {
        g.act(|s| {
            s.settings.sound_prompted = true;
            s.settings.muted = !on;
        });
        if on {
            g.enable_music();
        }
        g.ui("sound", json!({ "on": on }));
        g.apply_volume();
    };

    // Mount-time wiring: settings on the root, the narrow layout, audio after a gesture, event toasts.
    g.peek(apply_settings_dom);
    if let Ok(Some(mq)) = browser::window().match_media("(max-width: 1100px)") {
        browser::listen::<web_sys::MediaQueryListEvent>(&mq.into(), "change", move |e| {
            narrow.set(e.matches())
        });
    }
    // Browsers need a gesture before audio can start, and Safari can pause it again later: the
    // first gesture starts the music (if the sound is on), and every later one restarts it if paused.
    {
        let started = Rc::new(Cell::new(false));
        let win: web_sys::EventTarget = browser::window().into();
        for ev in ["pointerdown", "keydown"] {
            let started = started.clone();
            browser::listen::<web_sys::Event>(&win, ev, move |_| {
                if g.peek(|s| s.settings.muted) {
                    return;
                }
                if started.replace(true) {
                    g.revive_music();
                } else {
                    g.enable_music();
                }
            });
        }
    }
    let last_announce = Cell::new(-1e9);
    g.on_event(move |e| {
        let now = browser::perf_now();
        let res_name = |k: &str| res_by_key(k).map_or_else(|| k.to_string(), |r| r.name.clone());
        match e {
            GameEvent::Discover { key } => {
                g.toast(
                    &format!("Discovered {} ({key})", res_name(key)),
                    ToastKind::Discover,
                );
                if now - last_announce.get() > 10_000.0 {
                    last_announce.set(now);
                    announce(&format!("New resonance: {}", res_name(key)));
                }
            }
            // Levels show in the Codex; a notification for each would repeat all game long.
            GameEvent::Level { .. } => {}
            GameEvent::Gc { log, .. } => {
                if now - last_announce.get() > 10_000.0 && g.peek(|s| s.stats.gcs) < 50.0 {
                    last_announce.set(now);
                    announce(&format!("Grand Conjunction: {}", fmt_l(*log)));
                }
            }
            GameEvent::Comet { caught } => {
                if *caught {
                    g.toast(
                        "Comet caught: that Grand Conjunction rang five times as bright.",
                        ToastKind::Comet,
                    );
                }
            }
            GameEvent::Vigil { id } => {
                let v = vigil_by_id(id);
                let rank = g.peek(|s| vigil_rank(s, id));
                let text = if rank > 1.0 {
                    format!(
                        "Vigil kept: {}, rank {}. Polestars +{}%.",
                        v.map_or("", |v| v.name),
                        js_number_to_string(rank),
                        js_number_to_string((econ().vigil_rank_bonus * 100.0).round())
                    )
                } else {
                    format!(
                        "Vigil kept: {}. {}",
                        v.map_or("", |v| v.name),
                        v.map_or("", |v| v.reward)
                    )
                };
                g.toast(&text, ToastKind::Vigil);
            }
            GameEvent::DawnOpen => {
                g.toast("The Dawn is open.", ToastKind::Discover);
                announce("The Dawn is open.");
            }
            // The Journal tab counts unread pages; screen readers hear of them here.
            GameEvent::Journal { .. } => announce("New journal page."),
            GameEvent::Ended => ending_open.set(true),
            GameEvent::Syzygy { .. } => {}
        }
    });

    let tab_button = move |(t, label): (Tab, &'static str)| {
        let badge = move || {
            let n = if tab.get() == Tab::Journal || t != Tab::Journal {
                0.0
            } else {
                unread.get()
            };
            (n > 0.0).then(|| view! { <span class="badge">{brass_engine::decimal::js_number_to_string(n)}</span> })
        };
        view! {
            <button
                role="tab"
                id=format!("tab-{}", t.id())
                aria-selected=move || if tab.get() == t { "true" } else { "false" }
                aria-controls=format!("panel-{}", t.id())
                on:click=move |_| {
                    tab.set(t);
                    g.ui("tab", json!({ "tab": t.id() }));
                }
            >
                {label}
                {badge}
            </button>
        }
    };

    let confirm_text = move || {
        confirm
            .0
            .with(|c| c.as_ref().map(|c| c.text.clone()).unwrap_or_default())
    };
    let confirm_ok = move || {
        confirm
            .0
            .with(|c| c.as_ref().map(|c| c.ok.clone()).unwrap_or_default())
    };

    view! {
        <div class="app" class:intro=move || intro.get()>
            <TopBar on_dawn=Callback::new(move |_| dawn_open.set(true)) on_settings=Callback::new(move |_| settings_open.set(true)) />
            <Show when=move || !intro.get() && !narrow.get()>
                <Workbench />
            </Show>
            <OrreryPanel />
            <aside class="side" aria-label="Panels">
                <div class="tabs" role="tablist">
                    <For each=move || tabs.get() key=|(t, _)| *t children=tab_button />
                </div>
                <div
                    class="tabpanel"
                    role="tabpanel"
                    id=move || format!("panel-{}", tab.get().id())
                    aria-labelledby=move || format!("tab-{}", tab.get().id())
                    tabindex="-1"
                >
                    {move || match tab.get() {
                        Tab::Bench => view! { <Workbench in_tab=true /> }.into_any(),
                        Tab::Works => view! { <Works /> }.into_any(),
                        Tab::Codex => view! { <Codex /> }.into_any(),
                        Tab::Firmament => view! { <Firmament /> }.into_any(),
                        Tab::Vigils => view! { <Vigils /> }.into_any(),
                        Tab::Halls => view! { <Halls /> }.into_any(),
                        Tab::Journal => view! { <Journal /> }.into_any(),
                        Tab::Stats => view! { <Stats /> }.into_any(),
                    }}
                </div>
            </aside>
            <Show when=move || !intro.get() fallback=|| view! { <div class="eph"></div> }>
                <Ephemeris />
            </Show>
        </div>

        <Show when=move || g.sandbox>
            <div class="sandbox" role="region" aria-label="Sandbox">
                "Sandbox: a copy of a playtest save. Nothing here is saved or recorded."
            </div>
        </Show>
        <div class="prompts">
            <Show when=move || !g.sandbox && !g.notice_seen.get()>
                <div class="notice" role="region" aria-label="Playtest notice">
                    <p>
                        "This is a playtest. If you agree, the game sends how you play to its maker to help tune it: what you buy and tune, copies of your save, when you play, your browser type and screen size, the site that linked you here, and error reports. Nothing is sent until you choose, and you can stop or delete it in Settings."
                    </p>
                    <div class="row">
                        <button class="primary" on:click=move |_| g.acknowledge(true)>"That’s fine"</button>
                        <button on:click=move |_| g.acknowledge(false)>"Don’t send my play"</button>
                    </div>
                </div>
            </Show>
            <Show when=move || g.read(|s| s.works.mainspring && !s.settings.sound_prompted)>
                <div class="sound" role="region" aria-label="Sound">
                    <span>"The orrery makes music as it turns. Turn the sound on?"</span>
                    <button class="primary" on:click=move |_| sound_choice(true)>"Turn sound on"</button>
                    <button on:click=move |_| sound_choice(false)>"Not now"</button>
                </div>
            </Show>
        </div>

        <Show when=move || dawning.get()>
            <div class="dawn-wash" aria-hidden="true"></div>
        </Show>
        <ToastList toasts=g.toasts hidden=modal_open />
        <p class="sr-only">"Screen reader announcements"</p>
        <div id="live-region" class="sr-only" aria-live="polite"></div>

        <Settings open=settings_open on_close=Callback::new(move |_| settings_open.set(false)) />
        <Almanac />
        <Ending open=ending_open on_close=Callback::new(move |_| ending_open.set(false)) />

        <Modal open=dawn_open on_close=Callback::new(move |_| dawn_open.set(false)) title="Take the Dawn?">
            <p>
                "The Night ends. You gain "
                <span class="num light">{move || format!("{} Starlight", fmt(g.read(dawn_gain)))}</span>
                " for tonight’s brightest chord, "
                <span class="num">{move || fmt_l(g.read(|s| s.brightest))}</span>
                ", and its star returns to the sky."
            </p>
            <p class="small">
                "A Night pays for its length: at this brightness, "
                <span class="num">{move || fmt(g.read(dawn_rate))}</span>
                " Starlight for every "
                <span class="num">{fmt_time(econ().starlight.full_night_sec)}</span>
                ". This one has lasted "
                <span class="num">{move || fmt_time(g.read(|s| s.night_time))}</span>
                "."
                <Show when=move || g.read(night_share) < 1.0>
                    " A Night shorter than that pays less than its share."
                </Show>
            </p>
            <p class="small dim">
                "Reset: Lumen, spheres, mass, escapements, depth and wheels. Kept: Starlight, the Firmament, the Codex and its Insight, the journal."
            </p>
            <div class="actions">
                <button autofocus on:click=move |_| dawn_open.set(false)>"Not yet"</button>
                <button class="primary" disabled=move || !g.read(can_dawn) on:click=move |_| take_dawn()>
                    "Take the Dawn"
                </button>
            </div>
        </Modal>

        <Modal open=Signal::derive(move || confirm.0.with(Option::is_some)) on_close=Callback::new(move |_| confirm.0.set(None)) title="Are you sure?">
            <p>{confirm_text}</p>
            <div class="actions">
                <button autofocus on:click=move |_| confirm.0.set(None)>"Cancel"</button>
                <button
                    class="primary"
                    on:click=move |_| {
                        let run = confirm.0.with_untracked(|c| c.as_ref().map(|c| c.run.clone()));
                        confirm.0.set(None);
                        if let Some(run) = run {
                            run();
                        }
                    }
                >
                    {confirm_ok}
                </button>
            </div>
        </Modal>

        <Modal open=g.other_tab on_close=Callback::new(|_| {}) dismissable=false title="The orrery is running in another tab">
            <p>"Only one tab can run and save the game at a time, so this one has paused."</p>
            <div class="actions">
                <button class="primary" autofocus on:click=move |_| g.take_over()>"Play here instead"</button>
            </div>
        </Modal>

        <Modal open=Signal::derive(move || g.message.with(Option::is_some)) on_close=Callback::new(move |_| g.message.set(None)) title="A note about your save">
            <p>{move || g.message.get().unwrap_or_default()}</p>
            <form method="dialog" class="actions">
                <button autofocus>"Understood"</button>
            </form>
        </Modal>
    }
}

/// Ask before something that cannot be undone (`confirm(text, ok, run)` in the Svelte app).
impl Confirm {
    pub fn ask(&self, text: impl Into<String>, ok: impl Into<String>, run: impl Fn() + 'static) {
        self.0.set(Some(ConfirmReq {
            text: text.into(),
            ok: ok.into(),
            run: Rc::new(run),
        }));
    }
}
