//! Port of src/app/components/TopBar.svelte.

use crate::format::{fmt, fmt_d, fmt_l, js_to_fixed};
use crate::game::Store;
use crate::helpers::rate_log;
use brass_engine::decimal::js_number_to_string;
use brass_engine::derived::tempo;
use brass_engine::prestige::{can_dawn, dawn_gain};
use leptos::prelude::*;

#[component]
pub fn TopBar(on_dawn: Callback<()>, on_settings: Callback<()>) -> impl IntoView {
    let g = expect_context::<Store>();
    let beats = move || {
        let t = g.read(tempo);
        if t < 10.0 {
            js_to_fixed(t, 2)
        } else {
            js_to_fixed(t, 1)
        }
    };
    let night = move || {
        g.read(|s| {
            let age = if s.precessions != 0.0 {
                format!(", Age {}", js_number_to_string(s.age))
            } else {
                String::new()
            };
            let vigil = if s.vigil.is_some() { ", Vigil" } else { "" };
            format!("Night {}{age}{vigil}", js_number_to_string(s.night))
        })
    };
    view! {
        <header class="top bar">
            <div class="lumen">
                <span class="amount num light" aria-label="Lumen">{move || g.read(|s| fmt_d(s.lumen))}</span>
                " "
                <span class="unit">"Lumen"</span>
            </div>
            <Show when=move || g.read(|s| s.works.mainspring)>
                <div class="stat small">
                    <span class="num">{move || fmt_l(g.read(rate_log))}</span>
                    " "
                    <span class="dim">"per second, on average"</span>
                </div>
                <div class="stat small">
                    <span class="num">{beats}</span>
                    " "
                    <span class="dim">"beats a second"</span>
                </div>
            </Show>
            <div class="grow"></div>
            <Show when=move || g.read(|s| s.starlight_total > 0.0)>
                <div class="stat" title="Starlight: spend it on the Firmament">
                    <span class="star">"★"</span>
                    " "
                    <span class="num">{move || fmt(g.read(|s| s.starlight))}</span>
                </div>
            </Show>
            <Show when=move || g.read(|s| s.polestars_total > 0.0)>
                <div class="stat" title="Polestars: spend them on Halls and Axioms">
                    <span class="star">"✦"</span>
                    " "
                    <span class="num">{move || fmt(g.read(|s| s.polestars))}</span>
                </div>
            </Show>
            <Show when=move || g.read(|s| s.dawns > 0.0 || s.flags.truthy("dawnOpen"))>
                <div class="stat small dim">{night}</div>
            </Show>
            <Show when=move || g.read(can_dawn)>
                <button class="primary dawn" on:click=move |_| on_dawn.run(())>
                    "Take the Dawn "
                    <span class="num">{move || format!("+{} ★", fmt(g.read(dawn_gain)))}</span>
                </button>
            </Show>
            <button class="gear" on:click=move |_| on_settings.run(()) aria-label="Settings">
                "⚙"
            </button>
        </header>
    }
}
