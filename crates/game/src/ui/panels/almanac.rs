//! Port of src/app/components/Almanac.svelte.

use crate::format::{fmt, fmt_l, fmt_time};
use crate::game::{Almanac as Away, Store};
use crate::playtest::jnum;
use crate::ui::modal::Modal;
use brass_engine::decimal::{js_number_to_string, js_round};
use leptos::prelude::*;
use serde_json::json;

/// JavaScript truthiness of a number.
fn truthy(x: f64) -> bool {
    x != 0.0 && !x.is_nan()
}

#[component]
pub fn Almanac() -> impl IntoView {
    let g = expect_context::<Store>();
    Effect::new(move |_| {
        if let Some(a) = g.almanac.get() {
            g.ui(
                "almanac",
                json!({ "away": jnum(js_round(a.away_sec)), "ran": jnum(js_round(a.rep.seconds)), "capped": a.capped }),
            );
        }
    });
    // The contents stay in place while the dialog is closed, so its button is there to take focus.
    let with = move |f: fn(&Away) -> String| {
        move || g.almanac.with(|a| a.as_ref().map(f).unwrap_or_default())
    };
    let has = move |f: fn(&Away) -> bool| move || g.almanac.with(|a| a.as_ref().is_some_and(f));
    view! {
        <Modal
            open=Signal::derive(move || g.almanac.with(Option::is_some))
            on_close=Callback::new(move |_| g.dismiss_almanac())
            title="The Almanac"
            paper=true
        >
            <div class="almanac-body">
                <p>
                    {with(|a| {
                        format!(
                            "While you were away for {}, the orrery ran for {}{}.",
                            fmt_time(a.away_sec),
                            fmt_time(a.rep.seconds),
                            if a.capped { ", and then the mainspring ran down" } else { "" }
                        )
                    })}
                </p>
                <table>
                    <tbody>
                        <tr>
                            <th scope="row">"Beats"</th>
                            <td class="num">{with(|a| fmt(a.rep.beats))}</td>
                        </tr>
                        <tr>
                            <th scope="row">"Lumen earned"</th>
                            <td class="num">{with(|a| fmt_l(a.rep.lumen_log))}</td>
                        </tr>
                        <tr>
                            <th scope="row">"Grand Conjunctions"</th>
                            <td class="num">{with(|a| fmt(a.rep.gcs))}</td>
                        </tr>
                        <Show when=has(|a| truthy(a.rep.syzygies))>
                            <tr>
                                <th scope="row">"Syzygies"</th>
                                <td class="num">{with(|a| fmt(a.rep.syzygies))}</td>
                            </tr>
                        </Show>
                        <Show when=has(|a| truthy(a.rep.comets_caught))>
                            <tr>
                                <th scope="row">"Comets caught"</th>
                                <td class="num">{with(|a| fmt(a.rep.comets_caught))}</td>
                            </tr>
                        </Show>
                        <Show when=has(|a| truthy(a.rep.levels))>
                            <tr>
                                <th scope="row">"Resonance levels gained"</th>
                                <td class="num">{with(|a| fmt(a.rep.levels))}</td>
                            </tr>
                        </Show>
                        <Show when=has(|a| !a.rep.discoveries.is_empty())>
                            <tr>
                                <th scope="row">"New resonances"</th>
                                <td class="num">
                                    {with(|a| js_number_to_string(a.rep.discoveries.len() as f64))}
                                </td>
                            </tr>
                        </Show>
                    </tbody>
                </table>
                <Show when=has(|a| a.capped)>
                    <p class="small">
                        "Wind a longer mainspring (the Escapement constellation, or Perpetual Motion) to keep it running longer."
                    </p>
                </Show>
                <form method="dialog" class="actions">
                    <button class="ink" autofocus>"Back to the bench"</button>
                </form>
            </div>
        </Modal>
    }
}
