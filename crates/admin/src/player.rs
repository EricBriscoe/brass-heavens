//! One player's page: who they are, how their play grew, their snapshots and what they did.

use crate::api::{EventRow, PlayerDetail, parse};
use crate::chart::{Mark, Pt};
use crate::chart_view::LineChart;
use crate::client::{self, ApiError};
use crate::describe::describe;
use crate::funnel::PACING;
use crate::js;
use crate::replay::{build_timeline, pos_of};
use crate::replay_view::Replay;
use crate::ui::local_time;
use brass_game::format::fmt_time;
use leptos::html::Dialog;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Map, Value};
use std::collections::HashMap;

/// Where the admin page leaves a save for `/?sandbox` to open (same origin, so localStorage is shared).
pub const SANDBOX_KEY: &str = "brass-heavens/sandbox";

const KINDS: [(&str, bool); 7] = [
    ("act", true),
    ("milestone", true),
    ("ev", false),
    ("ui", false),
    ("flag", true),
    ("err", true),
    ("session", true),
];

fn enc(s: &str) -> String {
    js_sys::encode_uri_component(s).into()
}

fn local_clock(t: f64) -> String {
    let lang = web_sys::window()
        .and_then(|w| w.navigator().language())
        .unwrap_or_else(|| "en-US".into());
    js_sys::Date::new(&t.into())
        .to_locale_time_string(&lang)
        .into()
}

/// What Svelte prints for a value: nothing for null or missing.
fn shown(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        other => js::str(other),
    }
}

fn opt(v: Option<f64>) -> String {
    v.map_or(String::new(), brass_engine::decimal::js_number_to_string)
}

fn fmt_min(m: f64) -> String {
    fmt_time(m * 60.0)
}

fn fmt_log_y(y: f64) -> String {
    format!(
        "10^{}",
        brass_engine::decimal::js_number_to_string(
            brass_engine::decimal::js_round(y * 10.0) / 10.0
        )
    )
}

/// Saves fetched for this page, by snapshot id.
#[derive(Clone, Copy)]
pub struct Saves(StoredValue<HashMap<String, String>>);

impl Default for Saves {
    fn default() -> Self {
        Saves::new()
    }
}

impl Saves {
    /// No saves yet, owned by the current reactive owner (the player page).
    pub fn new() -> Saves {
        Saves(StoredValue::new(HashMap::new()))
    }

    /// A save already fetched.
    /// None also once the page is closed: a replay's fetches can finish after the admin has left.
    pub fn cached(self, snap: &str) -> Option<String> {
        self.0.try_with_value(|m| m.get(snap).cloned()).flatten()
    }

    pub async fn get(self, snap: &str) -> Result<String, ApiError> {
        let Some(have) = self.0.try_with_value(|m| m.get(snap).cloned()) else {
            return Err(ApiError::Other("The player page was closed.".into()));
        };
        if let Some(s) = have {
            return Ok(s);
        }
        let full: crate::api::SnapshotFull =
            client::get(&format!("snapshot/{}", enc(snap))).await?;
        self.0.try_update_value(|m| {
            m.insert(snap.to_string(), full.save.clone());
        });
        Ok(full.save)
    }
}

/// Open a save in a non-saving, non-recording copy of the game in a new tab.
pub fn open_sandbox(save: &str) {
    let Some(w) = web_sys::window() else { return };
    if let Ok(Some(ls)) = w.local_storage() {
        let _ = ls.set_item(SANDBOX_KEY, save);
    }
    let _ = w.open_with_url_and_target("/?sandbox", "_blank");
}

#[component]
pub fn PlayerPage(id: String, on_back: Callback<()>, on_deleted: Callback<()>) -> impl IntoView {
    let data = RwSignal::new(None::<PlayerDetail>);
    let error = RwSignal::new(String::new());
    let saves = Saves::new();
    {
        let id = id.clone();
        spawn_local(async move {
            match client::get::<PlayerDetail>(&format!("player/{}", enc(&id))).await {
                Ok(d) => data.set(Some(d)),
                Err(ApiError::Unauthorized) => error.set("The token was refused.".into()),
                Err(ApiError::Other(m)) => error.set(m),
            }
        });
    }
    let confirm = NodeRef::<Dialog>::new();
    let del = {
        let id = id.clone();
        move || {
            let id = id.clone();
            spawn_local(async move {
                match client::delete(&format!("player/{}", enc(&id))).await {
                    Ok(()) => on_deleted.run(()),
                    Err(ApiError::Unauthorized) => error.set("The token was refused.".into()),
                    Err(ApiError::Other(m)) => error.set(m),
                }
            });
        }
    };
    let id2 = id.clone();

    view! {
        <div class="player stack">
            <div class="row"><button class="link" on:click=move |_| on_back.run(())>"← All players"</button></div>
            <Show when=move || !error.get().is_empty()><p class="warn" role="alert">{move || error.get()}</p></Show>
            {move || match data.get() {
                None => (error.get().is_empty()).then(|| view! { <p class="dim">"Loading…"</p> }).into_any(),
                Some(d) => view! { <Detail id=id2.clone() d=d saves=saves confirm=confirm /> }.into_any(),
            }}
        </div>
        <dialog node_ref=confirm closedby="any" aria-labelledby="del-title">
            <h1 id="del-title">"Delete this player’s data?"</h1>
            <p>"Every event, metric and snapshot recorded for this player is removed from the server. This cannot be undone."</p>
            <div class="row">
                <button autofocus=true on:click=move |_| { if let Some(d) = confirm.get_untracked() { d.close(); } }>"Keep it"</button>
                <button class="danger" on:click=move |_| { if let Some(d) = confirm.get_untracked() { d.close(); } del(); }>"Delete"</button>
            </div>
        </dialog>
    }
}

#[component]
fn Detail(id: String, d: PlayerDetail, saves: Saves, confirm: NodeRef<Dialog>) -> impl IntoView {
    let metrics: Vec<Map<String, Value>> = d
        .metrics
        .iter()
        .map(|m| parse(m.data.as_deref()).unwrap_or_default())
        .collect();
    let finite = |m: &Map<String, Value>, k: &str| {
        m.get(k).and_then(Value::as_f64).filter(|x| x.is_finite())
    };
    let play_min = |m: &Map<String, Value>| {
        m.get("play")
            .filter(|v| !v.is_null())
            .map_or(0.0, |v| js::number(Some(v)))
            / 60.0
    };
    let lumen: Vec<Pt> = metrics
        .iter()
        .filter_map(|m| finite(m, "lumen").map(|y| Pt { x: play_min(m), y }))
        .collect();
    let rate: Vec<Pt> = metrics
        .iter()
        .filter_map(|m| finite(m, "rate").map(|y| Pt { x: play_min(m), y }))
        .collect();
    let marks: Vec<Mark> = d
        .events
        .iter()
        .filter(|e| e.kind == "milestone")
        .filter_map(|e| parse::<Map<String, Value>>(e.data.as_deref()))
        .filter(|m| !js::truthy(m.get("late")))
        .filter_map(|m| {
            let x = js::number(m.get("play")) / 60.0;
            let id = m.get("id");
            let label = id
                .and_then(Value::as_str)
                .and_then(|i| PACING.iter().find(|p| p.id == i))
                .map_or_else(|| js::str(id), |p| p.label.to_string());
            x.is_finite().then_some(Mark { x, label })
        })
        .collect();
    let last_metric = metrics.last().cloned();
    // Metrics extend the last stretch of the replay to the last thing the player did.
    let mut all_events = d.events.clone();
    all_events.extend(d.metrics.iter().enumerate().map(|(i, m)| EventRow {
        id: format!("m{i}"),
        session_id: String::new(),
        kind: "metric".into(),
        at: m.at,
        gt: m.gt,
        data: None,
    }));
    let tl = build_timeline(&d.snapshots, &all_events);
    let tl2 = StoredValue::new(tl.clone());
    // A jump the replay should make (position, and a counter so the same place can be asked twice).
    let jump = RwSignal::new(None::<(f64, u64)>);
    let jump_to = move |at: f64, gt: f64| {
        let p = tl2.with_value(|tl| pos_of(tl, at, gt));
        jump.update(|j| *j = Some((p, j.map_or(0, |x| x.1 + 1))));
    };
    let device: Option<Map<String, Value>> = parse(d.player.device.as_deref());
    let device_line = format!(
        "{}{}",
        device.as_ref().map_or(String::new(), |dv| format!(
            "{} {} {}×{}",
            shown(dv.get("browser")),
            if js::truthy(dv.get("mobile")) {
                "phone/tablet"
            } else {
                "desktop"
            },
            js::str(dv.get("w")),
            js::str(dv.get("h"))
        )),
        d.player
            .build
            .as_ref()
            .map_or(String::new(), |b| format!(" · build {b}"))
    );

    let filters: Vec<(&'static str, RwSignal<bool>)> = KINDS
        .iter()
        .map(|(k, on)| (*k, RwSignal::new(*on)))
        .collect();
    let limit = RwSignal::new(300usize);
    let events = StoredValue::new(d.events.clone());
    let filters2 = filters.clone();
    let log = Memo::new(move |_| {
        let on: Vec<&str> = filters2
            .iter()
            .filter(|(_, s)| s.get())
            .map(|(k, _)| *k)
            .collect();
        events.with_value(|es| {
            es.iter()
                .rev()
                .filter(|e| on.contains(&e.kind.as_str()))
                .cloned()
                .collect::<Vec<_>>()
        })
    });

    view! {
        <header class="spread wrap">
            <div>
                <h2>{d.player.name.clone().unwrap_or_else(|| "Unnamed player".into())}</h2>
                <p class="small dim">{format!("{id} · {} sessions · first {} · last {}", d.sessions.len(), local_time(d.player.first_seen), local_time(d.player.last_seen))}</p>
                <p class="small dim">{device_line}</p>
            </div>
            <div class="small stack right">
                {last_metric.map(|m| view! {
                    <div>{format!(
                        "{} played · Night {} · Age {} · Codex {}",
                        fmt_time(m.get("play").filter(|v| !v.is_null()).map_or(0.0, |v| js::number(Some(v)))),
                        shown(m.get("night")), shown(m.get("age")), shown(m.get("codex"))
                    )}</div>
                })}
                <button class="danger" on:click=move |_| { if let Some(dl) = confirm.get_untracked() { let _ = dl.show_modal(); } }>"Delete this player’s data"</button>
            </div>
        </header>

        <Replay tl=tl saves=saves jump_to=jump />

        <section aria-labelledby="growth">
            <h3 id="growth">"Growth"</h3>
            <div class="charts">
                <LineChart title="Lumen held (log₁₀)".into() points=lumen marks=marks.clone() fmt_y=fmt_log_y fmt_x=fmt_min />
                <LineChart title="Income per second (log₁₀)".into() points=rate marks=marks fmt_y=fmt_log_y fmt_x=fmt_min />
            </div>
        </section>

        <section aria-labelledby="snaps">
            <h3 id="snaps">"Snapshots"</h3>
            <div class="scroll"><table>
                <thead><tr><th scope="col">"When"</th><th scope="col">"Why"</th><th scope="col">"Night · Age"</th><th scope="col">"Played"</th><th scope="col"><span class="sr-only">"Actions"</span></th></tr></thead>
                <tbody>
                    {d.snapshots.iter().rev().map(|sn| {
                        let sid = sn.id.clone();
                        let (at, gt) = (sn.at, sn.gt);
                        view! {
                            <tr>
                                <td>{local_time(sn.at)}</td>
                                <td>{sn.reason.clone().unwrap_or_default()}</td>
                                <td class="num">{format!("{} · {}", opt(sn.night), opt(sn.age))}</td>
                                <td class="num">{fmt_time(sn.play.unwrap_or(0.0))}</td>
                                <td class="row">
                                    <button on:click=move |_| jump_to(at, gt)>"Replay from here"</button>
                                    <button on:click=move |_| {
                                        let sid = sid.clone();
                                        spawn_local(async move { if let Ok(s) = saves.get(&sid).await { open_sandbox(&s); } });
                                    }>"Open in sandbox"</button>
                                </td>
                            </tr>
                        }
                    }).collect_view()}
                </tbody>
            </table></div>
        </section>

        <section aria-labelledby="log">
            <h3 id="log">"What they did"</h3>
            <fieldset class="row wrap small"><legend class="sr-only">"Show"</legend>
                {filters.into_iter().map(|(k, s)| view! { <label class="row"><input type="checkbox" bind:checked=s />" "{k}</label> }).collect_view()}
            </fieldset>
            <div class="scroll tall"><table>
                <thead><tr><th scope="col">"When"</th><th scope="col">"Game time"</th><th scope="col">"What"</th><th scope="col"><span class="sr-only">"Replay"</span></th></tr></thead>
                <tbody>
                    {move || log.with(|l| l.iter().take(limit.get()).map(|e| {
                        let (at, gt) = (e.at, e.gt);
                        view! {
                            <tr class:flag={e.kind == "flag" || e.kind == "err"}>
                                <td class="small">{local_clock(e.at)}</td>
                                <td class="num small">{fmt_time(e.gt)}</td>
                                <td>{describe(&e.kind, e.data.as_deref())}</td>
                                <td><button class="link" on:click=move |_| jump_to(at, gt)>"Replay here"</button></td>
                            </tr>
                        }
                    }).collect_view())}
                </tbody>
            </table></div>
            {move || {
                let n = log.with(Vec::len);
                (n > limit.get()).then(|| view! {
                    <button on:click=move |_| limit.update(|l| *l += 300)>{format!("Show 300 more ({} left)", n - limit.get_untracked())}</button>
                })
            }}
        </section>
    }
}
