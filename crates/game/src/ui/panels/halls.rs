//! Port of src/app/components/Halls.svelte (its `confirm` prop is the `Confirm` context).

use crate::format::{fmt_l, fmt_time};
use crate::game::{Src, Store};
use crate::ui::Confirm;
use brass_engine::commands::Command;
use brass_engine::content::axioms::{AXIOMS, AxiomDef};
use brass_engine::content::economy::econ;
use brass_engine::content::halls::HALLS;
use brass_engine::decimal::{js_number_to_string, js_to_fixed};
use brass_engine::derived::tempo;
use brass_engine::live::live;
use brass_engine::prestige::{
    axiom_cost, can_precess, great_chord_coverage, hall_cost, polestar_gain, polestar_rate,
};
use brass_engine::resonance::{all_res, res_by_key};
use brass_engine::state::GameState;
use leptos::prelude::*;

fn axiom_block(s: &GameState, id: &str) -> Option<&'static str> {
    if id == "lim16" && !s.axioms.truthy("lim12") {
        return Some("Needs the Duodecad first.");
    }
    if id == "p13" && !s.axioms.truthy("p11") {
        return Some("Needs the Eleventh Wheel first.");
    }
    None
}

/// How the Precession rule names the time one unit of Polestars takes.
fn age_unit() -> String {
    let full = econ().polestar.full_age_sec;
    if full == 86400.0 {
        "a day".into()
    } else {
        format!("every {}", fmt_time(full))
    }
}

#[component]
pub fn Halls() -> impl IntoView {
    let g = expect_context::<Store>();
    let confirm = expect_context::<Confirm>();
    let gain = move || js_number_to_string(g.read(polestar_gain));
    let covered = Memo::new(move |_| g.read(|s| great_chord_coverage(s, true).covered));

    let hall = move |(i, h): (usize, &'static brass_engine::content::halls::HallDef)| {
        let owned = move || g.read(|s| s.halls[i].owned);
        let cost = hall_cost(i);
        let affordable = move || g.read(|s| s.polestars >= cost);
        view! {
            <li>
                <div class="spread">
                    <h3 style:color=h.tint>{h.name}</h3>
                    <Show
                        when=owned
                        fallback=move || view! { <span class="num">{format!("{} ✦", js_number_to_string(cost))}</span> }
                    >
                        <span class="small dim">"built"</span>
                    </Show>
                </div>
                <p class="small">{h.rule}</p>
                <Show when=move || !owned()>
                    <button
                        class:ready=affordable
                        disabled=move || !affordable()
                        on:click=move |_| {
                            g.cmd(Command::BuyHall { h: i }, Src::Player);
                        }
                    >
                        "Build"
                    </button>
                </Show>
            </li>
        }
    };

    let axiom = move |a: &'static AxiomDef| {
        let id = a.id;
        let held = move || g.read(|s| s.axioms.truthy(id));
        let why = Memo::new(move |_| g.read(|s| axiom_block(s, id)));
        let cost = axiom_cost(id);
        let can = move || why.with(Option::is_none) && g.read(|s| s.polestars >= cost);
        view! {
            <li>
                <div class="spread">
                    <h3>{a.name}</h3>
                    <Show
                        when=held
                        fallback=move || view! { <span class="num">{format!("{} ✦", js_number_to_string(cost))}</span> }
                    >
                        <span class="small dim">"held"</span>
                    </Show>
                </div>
                <p class="small">{a.desc}</p>
                <Show when=move || !held()>
                    <div class="row">
                        <button
                            class:ready=can
                            disabled=move || !can()
                            on:click=move |_| {
                                g.cmd(Command::BuyAxiom { id: id.into() }, Src::Player);
                            }
                        >
                            "Take"
                        </button>
                        {move || why.get().map(|w| view! { <span class="tiny dim">{w}</span> })}
                    </div>
                </Show>
            </li>
        }
    };

    // (all Halls owned, the beats between their joint strikes, tempo, the beat now)
    let chord = move || {
        g.read(|s| {
            (
                s.halls.iter().all(|h| h.owned),
                live(s).all_l,
                tempo(s),
                s.beat,
            )
        })
    };
    let next_chord = move || {
        view! {
            <Show when=move || {
                let (all_owned, l, t, _) = chord();
                all_owned && l != f64::INFINITY && t > 0.0
            }>
                <p class="small">
                    <span class="dim">"All four Halls strike together every"</span>
                    " "
                    <span class="num">
                        {move || {
                            let (_, l, t, _) = chord();
                            format!("{} beats, {}", js_number_to_string(l), fmt_time(l / t))
                        }}
                    </span>
                    ". "
                    <span class="dim">"Next in"</span>
                    " "
                    <span class="num light">
                        {move || {
                            let (_, l, t, beat) = chord();
                            fmt_time((l - (beat % l)) / t)
                        }}
                    </span>
                </p>
            </Show>
        }
    };

    view! {
        <div class="panel stack halls-panel">
            <section>
                <h2>"Precession"</h2>
                <p class="small dim">
                    "Precession takes down the Firmament (the Automaton stays), and pays Polestars for the brightest chord of this Age, "
                    <span class="num">{move || fmt_l(g.read(|s| s.brightest_age))}</span>
                    ", for as long as the Age has lasted: "
                    <span class="num">{move || js_to_fixed(g.read(polestar_rate), 1)}</span>
                    " ✦ "
                    {age_unit()}
                    ", over "
                    <span class="num">{move || fmt_time(g.read(|s| s.age_time))}</span>
                    "."
                </p>
                <div class="row">
                    <button
                        class="primary"
                        disabled=move || !g.read(can_precess)
                        on:click=move |_| {
                            confirm.ask(
                                format!("Precess now for {} Polestars? Starlight and every Firmament star outside the Automaton are reset.", gain()),
                                "Precess",
                                move || {
                                    g.cmd(Command::Precess, Src::Player);
                                },
                            )
                        }
                    >
                        "Precess for "
                        <span class="num">{gain}</span>
                        " ✦"
                    </button>
                    <Show when=move || !g.read(|s| s.nodes.truthy("a.pole"))>
                        <span class="tiny dim">"Light The Pole in the Automaton first."</span>
                    </Show>
                </div>
            </section>

            <section>
                <h2>"Halls"</h2>
                <p class="small dim">
                    "Each Hall is another orrery sharing your Lumen, tempo and beat. When Halls strike together it is a Syzygy, and every pairing across them sounds."
                </p>
                <ul class="list">{HALLS.iter().enumerate().map(hall).collect_view()}</ul>
            </section>

            <section>
                <h2>"Axioms"</h2>
                <ul class="list">{AXIOMS.iter().map(axiom).collect_view()}</ul>
            </section>

            <Show when=move || g.read(|s| s.halls.iter().filter(|h| h.owned).count() >= 2)>
                <section>
                    <h2>"The Great Chord"</h2>
                    <p class="small dim">
                        "All 79 resonances, sounding in one Syzygy of all four Halls at 10^195 or brighter. This score counts what your drafts across every Hall would sound together: "
                        <span class="num light">{move || covered.with(Vec::len)}</span>
                        " of 79."
                    </p>
                    <ol class="score" aria-label="Great Chord score">
                        {all_res()
                            .iter()
                            .map(|r| {
                                let key = r.key.as_str();
                                let name = res_by_key(key).map_or("", |d| d.name.as_str());
                                view! {
                                    <li class:on=move || covered.with(|c| c.iter().any(|k| k == key)) title=format!("{key} {name}")>
                                        {key}
                                    </li>
                                }
                            })
                            .collect_view()}
                    </ol>
                    {next_chord()}
                </section>
            </Show>
        </div>
    }
}
