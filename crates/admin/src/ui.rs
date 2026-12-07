//! The dashboard's Leptos views. Markup, labels and copy follow the Svelte dashboard exactly.

use crate::api::{Overview, PlayerRow, parse};
use crate::client::{self, ApiError};
use crate::funnel::funnel;
use brass_game::format::fmt_time;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::Value;

fn now_ms() -> f64 {
    js_sys::Date::now()
}

fn ago(t: f64) -> String {
    let m = brass_engine::decimal::js_round((now_ms() - t) / 60000.0);
    if m < 1.0 {
        "just now".into()
    } else if m < 60.0 {
        format!("{m} min ago")
    } else if m < 48.0 * 60.0 {
        format!("{} h ago", brass_engine::decimal::js_round(m / 60.0))
    } else {
        format!("{} days ago", brass_engine::decimal::js_round(m / 1440.0))
    }
}

/// `new Date(t).toLocaleString()` in the browser's language.
pub fn local_time(t: f64) -> String {
    let lang = web_sys::window()
        .and_then(|w| w.navigator().language())
        .unwrap_or_else(|| "en-US".into());
    js_sys::Date::new(&t.into())
        .to_locale_string(&lang, &wasm_bindgen::JsValue::UNDEFINED)
        .into()
}

fn hash_player() -> Option<String> {
    let hash = web_sys::window()?.location().hash().ok()?;
    let q = web_sys::UrlSearchParams::new_with_str(hash.trim_start_matches('#')).ok()?;
    q.get("player").filter(|p| !p.is_empty())
}

fn set_hash(player: Option<&str>) {
    let Some(w) = web_sys::window() else { return };
    let url = match player {
        Some(p) => format!("#player={}", js_sys::encode_uri_component(p)),
        None => w.location().pathname().unwrap_or_default(),
    };
    if let Ok(h) = w.history() {
        let _ = h.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&url));
    }
}

#[component]
pub fn App() -> impl IntoView {
    let token = RwSignal::new(String::new());
    let remember = RwSignal::new(false);
    let authed = RwSignal::new(client::get_token().is_some());
    let message = RwSignal::new(String::new());
    let data = RwSignal::new(None::<Overview>);
    let player = RwSignal::new(hash_player());

    let refresh = move || {
        spawn_local(async move {
            match client::get::<Overview>("overview").await {
                Ok(d) => data.set(Some(d)),
                Err(ApiError::Unauthorized) => {
                    client::clear_token();
                    authed.set(false);
                    message.set("That token was refused.".into());
                }
                Err(ApiError::Other(m)) => message.set(m),
            }
        })
    };
    Effect::new(move |_| {
        if authed.get() {
            refresh();
        }
    });
    Effect::new(move |_| set_hash(player.get().as_deref()));

    let open = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let t = token.get_untracked().trim().to_string();
        if t.is_empty() {
            return;
        }
        client::set_token(&t, remember.get_untracked());
        token.set(String::new());
        message.set(String::new());
        authed.set(true);
    };
    let sign_out = move |_| {
        client::clear_token();
        authed.set(false);
        data.set(None);
    };

    view! {
        <header class="top spread">
            <h1>"Brass Heavens · Playtest review"</h1>
            <Show when=move || authed.get()>
                <div class="row">
                    <button on:click=move |_| refresh()>"Refresh"</button>
                    <button class="link" on:click=sign_out>"Sign out"</button>
                </div>
            </Show>
        </header>
        <main>
            {move || {
                if !authed.get() {
                    view! {
                        <form class="gate stack" on:submit=open>
                            <label class="stack">"Admin token " <input type="password" autocomplete="current-password" bind:value=token /></label>
                            <label class="row small"><input type="checkbox" bind:checked=remember />" Remember on this device"</label>
                            <div><button class="primary" type="submit">"Open"</button></div>
                            <Show when=move || !message.get().is_empty()>
                                <p class="warn" role="alert">{move || message.get()}</p>
                            </Show>
                            <p class="small dim">"The token is in the file " <code>".playtest-admin-token"</code> " at the root of the game’s repository."</p>
                        </form>
                    }
                    .into_any()
                } else if let Some(id) = player.get() {
                    view! {
                        <crate::player::PlayerPage
                            id=id
                            on_back=Callback::new(move |_| player.set(None))
                            on_deleted=Callback::new(move |_| {
                                player.set(None);
                                refresh();
                            })
                        />
                    }
                    .into_any()
                } else if let Some(d) = data.get() {
                    view! { <OverviewPage data=d on_open=Callback::new(move |id: String| player.set(Some(id))) /> }.into_any()
                } else {
                    view! {
                        <p class="dim">
                            {move || { let m = message.get(); if m.is_empty() { "Loading…".to_string() } else { m } }}
                        </p>
                    }
                    .into_any()
                }
            }}
        </main>
    }
}

fn num(v: Option<&Value>) -> String {
    match v {
        Some(Value::Number(n)) => {
            brass_engine::decimal::js_number_to_string(n.as_f64().unwrap_or(f64::NAN))
        }
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => "undefined".into(),
        Some(other) => other.to_string(),
    }
}

fn player_row(p: PlayerRow, on_open: Callback<String>) -> impl IntoView {
    let m: Option<serde_json::Map<String, Value>> = parse(p.last_metric.as_deref());
    let d: Option<serde_json::Map<String, Value>> = parse(p.device.as_deref());
    let id = p.id.clone();
    let name = p
        .name
        .clone()
        .unwrap_or_else(|| format!("Player {}", p.id.chars().take(6).collect::<String>()));
    let played = m.as_ref().map_or("—".into(), |m| {
        fmt_time(m.get("play").and_then(Value::as_f64).unwrap_or(0.0))
    });
    let night_age = m.as_ref().map_or("—".into(), |m| {
        format!("{} · {}", num(m.get("night")), num(m.get("age")))
    });
    let codex = m
        .as_ref()
        .and_then(|m| m.get("codex"))
        .filter(|v| !v.is_null())
        .map_or("—".into(), |v| num(Some(v)));
    let device = d.map_or(String::new(), |d| {
        let browser = d.get("browser").and_then(Value::as_str).unwrap_or("");
        let touch = d
            .get("mobile")
            .is_some_and(|v| v.as_bool().unwrap_or(false));
        format!("{browser} {}", if touch { "touch" } else { "desktop" })
    });
    view! {
        <tr>
            <td><button class="link" on:click=move |_| on_open.run(id.clone())>{name}</button></td>
            <td>{ago(p.last_seen)}</td>
            <td class="num">{p.sessions}</td>
            <td class="num">{played}</td>
            <td class="num">{night_age}</td>
            <td class="num">{codex}</td>
            <td class="num" class:warn={p.flags > 0.0} title="Macro or script signs on the crank">{p.flags}</td>
            <td class="num" class:warn={p.errors > 0.0}>{p.errors}</td>
            <td class="small">{device}</td>
        </tr>
    }
}

#[component]
pub fn OverviewPage(data: Overview, on_open: Callback<String>) -> impl IntoView {
    let rows = funnel(data.players.len(), &data.milestones);
    let count = data.players.len();
    let players = data.players.clone();
    let errors = data.errors.clone();
    view! {
        <section aria-labelledby="players-title">
            <h2 id="players-title">{format!("Players ({count})")}</h2>
            {if players.is_empty() {
                view! {
                    <p class="dim">"No one has played yet. Share the game link; players appear here a few seconds after they answer the playtest notice."</p>
                }
                .into_any()
            } else {
                view! {
                    <div class="scroll"><table>
                        <thead><tr>
                            <th scope="col">"Player"</th><th scope="col">"Last seen"</th><th scope="col">"Sessions"</th><th scope="col">"Played"</th>
                            <th scope="col">"Night · Age"</th><th scope="col">"Codex"</th><th scope="col">"Flags"</th><th scope="col">"Errors"</th><th scope="col">"Device"</th>
                        </tr></thead>
                        <tbody>{players.into_iter().map(|p| player_row(p, on_open)).collect_view()}</tbody>
                    </table></div>
                }
                .into_any()
            }}
        </section>
        <section aria-labelledby="funnel-title">
            <h2 id="funnel-title">"Milestones"</h2>
            <p class="small dim">"Share of players who reached each milestone, and the median play time it took them, beside the design’s target for a typical player."</p>
            <div class="scroll"><table class="funnel">
                <thead><tr><th scope="col">"Milestone"</th><th scope="col">"Reached"</th><th scope="col">"Median play time"</th><th scope="col">"Target"</th><th scope="col">"Balance bot"</th></tr></thead>
                <tbody>
                    {rows.into_iter().map(|r| {
                        let width = format!("{}rem", brass_engine::decimal::js_round(r.share * 8.0));
                        let pct = brass_engine::decimal::js_round(r.share * 100.0);
                        view! {
                            <tr>
                                <th scope="row">{r.label}</th>
                                <td><span class="bar" style:width=width aria-hidden="true"></span> " " <span class="num">{format!("{} ({pct}%)", r.reached)}</span></td>
                                <td class="num">{r.median_min.map_or("—".into(), |m| fmt_time(m * 60.0))}</td>
                                <td class="dim">{r.target}</td>
                                <td class="dim num">{r.bot_min.map_or("—".into(), |m| fmt_time(m * 60.0))}</td>
                            </tr>
                        }
                    }).collect_view()}
                </tbody>
            </table></div>
        </section>
        {(!errors.is_empty()).then(|| view! {
            <section aria-labelledby="errors-title">
                <h2 id="errors-title">"Recent errors"</h2>
                <ul class="small">
                    {errors.into_iter().map(|e| {
                        let d: Option<serde_json::Map<String, Value>> = parse(e.data.as_deref());
                        let id = e.player_id.clone();
                        let who = e.name.clone().unwrap_or_else(|| e.player_id.chars().take(6).collect());
                        let what = format!(" {}: {}: {}", local_time(e.at), num(d.as_ref().and_then(|d| d.get("where"))), num(d.as_ref().and_then(|d| d.get("msg"))));
                        view! { <li><button class="link" on:click=move |_| on_open.run(id.clone())>{who}</button>{what}</li> }
                    }).collect_view()}
                </ul>
            </section>
        })}
    }
}
