//! Port of src/app/components/Vigils.svelte (its `confirm` prop is the `Confirm` context: `expect_context::<Confirm>().ask(..)`).

use crate::format::fmt_l;
use crate::game::{Src, Store};
use crate::ui::Confirm;
use brass_engine::commands::Command;
use brass_engine::content::economy::econ;
use brass_engine::content::vigils::{VIGILS, VigilDef, vigil_by_id};
use brass_engine::decimal::js_number_to_string;
use brass_engine::derived::{vigil_max_rank, vigil_next_goal, vigil_rank};
use brass_engine::prestige::can_dawn;
use leptos::prelude::*;

/// What each rank after the first adds to an Age's Polestars, in percent.
fn rank_percent() -> String {
    js_number_to_string((econ().vigil_rank_bonus * 100.0).round())
}

fn rank_label(rank: f64) -> String {
    if vigil_max_rank() > 1.0 {
        format!(
            "rank {} of {}",
            js_number_to_string(rank),
            js_number_to_string(vigil_max_rank())
        )
    } else {
        "kept".into()
    }
}

/// The goal and reward line of a Vigil at `rank`, whose next rank needs a chord of `next`.
fn goal_line(v: &VigilDef, rank: f64, next: Option<f64>) -> String {
    match (rank >= 1.0, next) {
        (false, Some(goal)) => format!("Goal: a chord of {}. Reward: {}", fmt_l(goal), v.reward),
        (true, Some(goal)) => format!(
            "Kept: {} Next rank: a chord of {}, for Polestars +{}%.",
            v.reward,
            fmt_l(goal),
            rank_percent()
        ),
        (_, None) => format!("Kept: {}", v.reward),
    }
}

#[component]
pub fn Vigils() -> impl IntoView {
    let g = expect_context::<Store>();
    let confirm = expect_context::<Confirm>();
    let active = Memo::new(move |_| g.read(|s| s.vigil.as_deref().and_then(vigil_by_id)));
    let dawn_open = Memo::new(move |_| g.read(can_dawn));

    let item = move |v: &'static VigilDef| {
        let id = v.id;
        let rank = move || g.read(|s| vigil_rank(s, id));
        let next = move || g.read(|s| vigil_next_goal(s, id));
        view! {
            <li>
                <div class="spread">
                    <h3>{v.name}</h3>
                    <Show when=move || { rank() >= 1.0 }>
                        <span class="small light">{move || rank_label(rank())}</span>
                    </Show>
                </div>
                <p class="small">{v.rule}</p>
                <p class="tiny dim">{move || goal_line(v, rank(), next())}</p>
                <Show when=move || g.read(|s| s.vigil.as_deref() != Some(id))>
                    <button
                        disabled=move || !dawn_open.get()
                        on:click=move |_| {
                            confirm.ask(
                                format!("Take the Dawn now and begin the Vigil of {}? {}", v.name, v.rule),
                                "Begin the Vigil",
                                move || {
                                    g.cmd(Command::StartVigil { id: id.into() }, Src::Player);
                                },
                            )
                        }
                    >
                        "Begin at Dawn"
                    </button>
                    <Show when=move || !dawn_open.get()>
                        <span class="tiny dim">"The Dawn is not open yet."</span>
                    </Show>
                </Show>
            </li>
        }
    };

    view! {
        <div class="panel vigils-panel">
            <p class="small dim">
                "A Vigil is one Night under one rule. Starting a Vigil takes the Dawn first. Reach the goal before your next Dawn and the reward is kept forever."
                <Show when=move || { vigil_max_rank() > 1.0 }>
                    {format!(
                        " A Vigil can be kept again at a harder goal, up to rank {}; each rank after the first adds {}% to the Polestars an Age earns.",
                        js_number_to_string(vigil_max_rank()),
                        rank_percent()
                    )}
                </Show>
            </p>
            {move || active.get().map(|a| {
                let id = a.id;
                view! {
                    <div class="active">
                        <h3>{format!("Keeping the Vigil of {}", a.name)}</h3>
                        <p class="small">{a.rule}</p>
                        <p class="small">
                            <span class="dim">
                                {move || if g.read(|s| vigil_next_goal(s, id)).is_some() { "Goal: a chord of" } else { "Every rank kept" }}
                            </span>
                            " "
                            <span class="num">{move || g.read(|s| vigil_next_goal(s, id)).map(fmt_l).unwrap_or_default()}</span>
                            " "
                            <span class="dim">"· best tonight within the rule"</span>
                            " "
                            <span class="num">{move || fmt_l(g.read(|s| s.vigil_best))}</span>
                        </p>
                        <Show when=move || { g.read(|s| vigil_rank(s, id)) >= 1.0 }>
                            <p class="small light">
                                {move || {
                                    let rank = g.read(|s| vigil_rank(s, id));
                                    if rank > 1.0 {
                                        format!("Rank {} kept.", js_number_to_string(rank))
                                    } else {
                                        "Kept. The reward is yours.".to_string()
                                    }
                                }}
                            </p>
                        </Show>
                    </div>
                }
            })}
            <ul class="list">{VIGILS.iter().map(item).collect_view()}</ul>
        </div>
    }
}
