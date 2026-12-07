//! The replay viewer: an orrery that re-plays a player's game, with play, speed, Hall and scrub
//! controls and a readout (port of src/admin/Replay.svelte).

use crate::player::{Saves, open_sandbox};
use crate::replay::{Replayer, Timeline};
use crate::ui::local_time;
use brass_engine::content::halls::HALLS;
use brass_engine::decimal::js_number_to_string;
use brass_engine::derived::tempo;
use brass_engine::live::live;
use brass_engine::save::{export_string, import_string};
use brass_engine::state::GameState;
use brass_game::browser;
use brass_game::format::{fmt_d, fmt_time, js_to_fixed};
use leptos::html::Canvas;
use leptos::prelude::*;
use leptos::task::spawn_local;

const SPEEDS: [f64; 5] = [1.0, 10.0, 60.0, 600.0, 3600.0];

/// Copy handles; the stored values read as gone once the viewer unmounts.
#[derive(Clone, Copy)]
struct Ctl {
    r: StoredValue<Replayer, LocalStorage>,
    saves: Saves,
    busy: StoredValue<bool, LocalStorage>,
    pending: StoredValue<Option<f64>, LocalStorage>,
    pos: RwSignal<f64>,
    tick: RwSignal<u64>,
    hall: RwSignal<usize>,
    playing: RwSignal<bool>,
    error: RwSignal<String>,
}

impl Ctl {
    /// Fetch the saves a move needs (cached by the page).
    async fn fetch(self, ids: Vec<String>) -> Result<(), String> {
        for id in ids {
            self.saves.get(&id).await.map_err(|e| match e {
                crate::client::ApiError::Unauthorized => "The token was refused.".to_string(),
                crate::client::ApiError::Other(m) => m,
            })?;
        }
        Ok(())
    }

    fn load(self) -> impl FnMut(&str) -> Result<GameState, String> {
        move |id| {
            let save = self
                .saves
                .cached(id)
                .ok_or_else(|| format!("The snapshot {id} is not loaded."))?;
            import_string(&save).map_err(|e| e.0)
        }
    }

    fn refresh(self) {
        let Some((pos, owned)) = self.r.try_with_value(|r| {
            (
                r.pos,
                r.state
                    .as_ref()
                    .map(|s| s.halls.iter().map(|h| h.owned).collect::<Vec<_>>()),
            )
        }) else {
            return;
        };
        self.pos.try_set(pos);
        if let Some(owned) = owned {
            if !owned
                .get(self.hall.try_get_untracked().unwrap_or(0))
                .copied()
                .unwrap_or(false)
            {
                self.hall
                    .try_set(owned.iter().position(|o| *o).unwrap_or(0));
            }
            self.tick.try_update(|n| *n += 1);
        }
    }

    fn seek(self, p: f64) -> Result<(), String> {
        let mut load = self.load();
        self.r
            .try_update_value(|r| r.seek(p, &mut load))
            .unwrap_or(Ok(()))
    }

    fn take_pending(self) -> Option<f64> {
        self.pending.try_update_value(Option::take).flatten()
    }

    fn fail(self, e: String) {
        self.error.try_set(e);
        self.playing.try_set(false);
    }

    /// Moves are queued so a fast scrub never runs two re-simulations at once; only the latest seek matters.
    fn pump(self) {
        if self
            .busy
            .try_update_value(|b| std::mem::replace(b, true))
            .unwrap_or(true)
        {
            return;
        }
        let c = self;
        spawn_local(async move {
            while let Some(p) = c.take_pending() {
                let ids = c.r.try_with_value(|r| r.needs_seek(p)).unwrap_or_default();
                let res = match c.fetch(ids).await {
                    Ok(()) => c.seek(p),
                    Err(e) => Err(e),
                };
                match res {
                    Ok(()) => c.refresh(),
                    Err(e) => {
                        c.fail(e);
                        break;
                    }
                }
            }
            c.busy.try_set_value(false);
        });
    }

    fn jump(self, p: f64) {
        self.playing.set(false);
        self.pending.set_value(Some(p));
        self.pump();
    }

    fn step(self, d: f64) {
        self.busy.set_value(true);
        let c = self;
        spawn_local(async move {
            let ids = c.r.try_with_value(|r| r.needs_step(d)).unwrap_or_default();
            let res = match c.fetch(ids).await {
                Ok(()) => {
                    let mut load = c.load();
                    c.r.try_update_value(|r| r.step(d, &mut load))
                        .unwrap_or(Ok(()))
                }
                Err(e) => Err(e),
            };
            match res {
                Ok(()) => {
                    c.refresh();
                    if c.r.try_with_value(|r| r.pos >= r.tl.end).unwrap_or(false) {
                        c.playing.try_set(false);
                    }
                }
                Err(e) => c.fail(e),
            }
            c.busy.try_set_value(false);
            // A scrub made while stepping.
            if c.pending.try_with_value(Option::is_some).unwrap_or(false) {
                c.pump();
            }
        });
    }
}

#[component]
pub fn Replay(
    tl: Timeline,
    saves: Saves,
    #[prop(into)] jump_to: Signal<Option<(f64, u64)>>,
) -> impl IntoView {
    let end = tl.end;
    let has_segments = !tl.segments.is_empty();
    let c = Ctl {
        r: StoredValue::new_local(Replayer::new(tl)),
        saves,
        busy: StoredValue::new_local(false),
        pending: StoredValue::new_local(None),
        pos: RwSignal::new(0.0),
        tick: RwSignal::new(0),
        hall: RwSignal::new(0),
        playing: RwSignal::new(false),
        error: RwSignal::new(String::new()),
    };
    let speed = RwSignal::new(60.0);
    let canvas = NodeRef::<Canvas>::new();

    // "Replay here" and "Replay from here" on the page.
    Effect::new(move |_| {
        if let Some((p, _)) = jump_to.get() {
            c.jump(p);
        }
    });

    c.jump(0.0);
    {
        let mut last = browser::perf_now();
        let mut stage = crate::stage::Stage::default();
        browser::every_frame(move |now| {
            // Gone once the viewer unmounts: stop.
            let Some(has_state) = c.r.try_with_value(|r| r.state.is_some()) else {
                return false;
            };
            let dt = f64::min(0.25, (now - last) / 1000.0);
            last = now;
            let busy = c.busy.try_get_value().unwrap_or(true);
            if has_state && !busy && c.playing.try_get_untracked().unwrap_or(false) {
                c.step(dt * speed.try_get_untracked().unwrap_or(60.0));
            }
            if let Some(el) = canvas.get_untracked() {
                let hall = c.hall.try_get_untracked().unwrap_or(0);
                let reduced = browser::media("(prefers-reduced-motion: reduce)");
                c.r.try_with_value(|r| {
                    if let Some(s) = &r.state {
                        stage.draw(&el, s, hall, now, reduced);
                    }
                });
            }
            true
        });
    }

    let view_of = move || {
        c.tick.track();
        c.r.with_value(|r| {
            let Some(s) = &r.state else {
                return (!has_segments).then(|| view! { <p class="dim">"No snapshots for this player yet."</p> }).into_any();
            };
            let pos = c.pos.get_untracked();
            let tuning: Vec<String> = live(s)
                .halls
                .iter()
                .map(|h| format!("{}: {}", HALLS[h.hall].name, h.c.periods.iter().map(|p| js_number_to_string(*p)).collect::<Vec<_>>().join(", ")))
                .collect();
            let n = |x: f64| js_number_to_string(x);
            let hand = format!(
                "{}{}{}",
                if s.works.mainspring { "Mainspring wound" } else { "Turned by hand" },
                if s.dawns != 0.0 { format!(", {} Dawns", n(s.dawns)) } else { String::new() },
                if s.precessions != 0.0 { format!(", {} Precessions", n(s.precessions)) } else { String::new() },
            );
            let seg = r.segment().map(|g| format!("From the snapshot “{}”, {}", g.snap.reason.clone().unwrap_or_default(), local_time(g.snap.at)));
            let drift = r.last_drift.map(|d| {
                let what = if d.abs() < 1e-6 { "none".to_string() } else { format!("{} orders of magnitude of Lumen", js_to_fixed(d, 4)) };
                format!("Drift at the last snapshot: {what}")
            });
            let save = export_string(s);
            view! {
                <div class="spread"><span class="dim">"Game time"</span><span class="num">{format!("{} of {}", fmt_time(pos), fmt_time(end))}</span></div>
                <div class="spread"><span class="dim">"Lumen"</span><span class="num">{fmt_d(s.lumen)}</span></div>
                <div class="spread"><span class="dim">"Night · Age"</span><span class="num">{format!("{} · {}", n(s.night), n(s.age))}</span></div>
                <div class="spread"><span class="dim">"Tempo"</span><span class="num">{format!("{} beats/s", js_to_fixed(tempo(s), 2))}</span></div>
                <div>{hand}</div>
                {tuning.into_iter().map(|t| view! { <div class="dim">{t}</div> }).collect_view()}
                {seg.map(|t| view! { <div class="dim">{t}</div> })}
                {drift.map(|t| view! { <div class="dim">{t}</div> })}
                <div><button on:click=move |_| open_sandbox(&save)>"Open this moment in sandbox"</button></div>
            }
            .into_any()
        })
    };
    let halls_owned = move || {
        c.tick.track();
        c.r.with_value(|r| {
            r.state
                .as_ref()
                .map(|s| {
                    s.halls
                        .iter()
                        .enumerate()
                        .filter(|(_, h)| h.owned)
                        .map(|(i, _)| i)
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        })
    };
    let (pos, hall, playing, error) = (c.pos, c.hall, c.playing, c.error);
    let on_input =
        move |e: leptos::ev::Event| c.jump(event_target_value(&e).parse().unwrap_or(0.0));

    view! {
        <section class="replay" aria-labelledby="replay-title">
            <h3 id="replay-title">"Replay"</h3>
            <div class="cols">
                <div class="stage" role="img" aria-label=move || format!("Replay of the orrery at {} of game time", fmt_time(pos.get()))>
                    <canvas node_ref=canvas></canvas>
                </div>
                <div class="side stack">
                    <div class="row wrap">
                        <button class="primary" on:click=move |_| playing.update(|p| *p = !*p) disabled=!has_segments>
                            {move || if playing.get() { "Pause" } else { "Play" }}
                        </button>
                        <label class="row small">
                            "Speed "
                            <select on:change=move |e| speed.set(event_target_value(&e).parse().unwrap_or(60.0))>
                                {SPEEDS.iter().map(|v| view! { <option value=js_number_to_string(*v) selected=*v == 60.0>{format!("{}×", js_number_to_string(*v))}</option> }).collect_view()}
                            </select>
                        </label>
                        {move || {
                            let owned = halls_owned();
                            (owned.len() > 1).then(|| view! {
                                <label class="row small">
                                    "Hall "
                                    <select on:change=move |e| hall.set(event_target_value(&e).parse().unwrap_or(0))>
                                        {owned.into_iter().map(|i| view! { <option value=i.to_string() selected=move || hall.get() == i>{HALLS[i].name}</option> }).collect_view()}
                                    </select>
                                </label>
                            })
                        }}
                    </div>
                    <input type="range" aria-label="Replay position" min="0" max=js_number_to_string(end) step="0.1" prop:value=move || js_number_to_string(pos.get()) on:input=on_input />
                    <div class="readout small stack" data-testid="replay-readout">
                        {view_of}
                        <Show when=move || !error.get().is_empty()><p class="warn" role="alert">{move || error.get()}</p></Show>
                    </div>
                </div>
            </div>
        </section>
    }
}
