//! Port of src/app/components/Vigils.svelte (its `confirm` prop is the `Confirm` context: `expect_context::<Confirm>().ask(..)`).

use crate::format::fmt_l;
use crate::game::{Src, Store};
use crate::ui::Confirm;
use brass_engine::commands::Command;
use brass_engine::content::vigils::{VIGILS, VigilDef, vigil_by_id};
use brass_engine::prestige::can_dawn;
use leptos::prelude::*;

#[component]
pub fn Vigils() -> impl IntoView {
    let g = expect_context::<Store>();
    let confirm = expect_context::<Confirm>();
    let active = Memo::new(move |_| g.read(|s| s.vigil.as_deref().and_then(vigil_by_id)));
    let dawn_open = Memo::new(move |_| g.read(can_dawn));

    let item = move |v: &'static VigilDef| {
        let id = v.id;
        let kept = move || g.read(|s| s.vigils_done.truthy(id));
        view! {
            <li>
                <div class="spread">
                    <h3>{v.name}</h3>
                    <Show when=kept>
                        <span class="small light">"kept"</span>
                    </Show>
                </div>
                <p class="small">{v.rule}</p>
                <p class="tiny dim">{format!("Goal: a chord of {}. Reward: {}", fmt_l(v.goal), v.reward)}</p>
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
            </p>
            {move || active.get().map(|a| {
                let id = a.id;
                view! {
                    <div class="active">
                        <h3>{format!("Keeping the Vigil of {}", a.name)}</h3>
                        <p class="small">{a.rule}</p>
                        <p class="small">
                            <span class="dim">"Goal: a chord of"</span>
                            " "
                            <span class="num">{fmt_l(a.goal)}</span>
                            " "
                            <span class="dim">"· best tonight within the rule"</span>
                            " "
                            <span class="num">{move || fmt_l(g.read(|s| s.vigil_best))}</span>
                        </p>
                        <Show when=move || g.read(|s| s.vigils_done.truthy(id))>
                            <p class="small light">"Kept. The reward is yours."</p>
                        </Show>
                    </div>
                }
            })}
            <ul class="list">{VIGILS.iter().map(item).collect_view()}</ul>
        </div>
    }
}
