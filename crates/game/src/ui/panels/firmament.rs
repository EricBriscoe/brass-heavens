//! Port of src/app/components/Firmament.svelte.

use crate::format::fmt;
use crate::game::{Src, Store};
use brass_engine::commands::Command;
use brass_engine::content::firmament::{
    CONSTELLATIONS, ConstellationDef, NODES, NodeDef, POLE_MIN_NODES, node_by_id,
};
use brass_engine::decimal::js_number_to_string;
use brass_engine::prestige::{node_blocker, node_cost};
use leptos::prelude::*;

fn sx(n: &NodeDef) -> String {
    js_number_to_string(n.x * 92.0 + 4.0)
}

fn sy(n: &NodeDef) -> String {
    js_number_to_string(n.y * 34.0 + 4.0)
}

#[component]
pub fn Firmament() -> impl IntoView {
    let g = expect_context::<Store>();
    let sel = RwSignal::new(None::<&'static str>);
    let lit = move || g.read(|s| s.nodes.len());

    let star = move |n: &'static NodeDef| {
        let id = n.id;
        let on = move || g.read(|s| s.nodes.truthy(id));
        let label = move || {
            g.read(|s| {
                if s.nodes.truthy(id) {
                    format!("{}: lit", n.name)
                } else {
                    format!(
                        "{}: {} Starlight",
                        n.name,
                        js_number_to_string(node_cost(s, id))
                    )
                }
            })
        };
        view! {
            <g
                class="star"
                class:lit=on
                class:ready=move || g.read(|s| !s.nodes.truthy(id) && node_blocker(s, id).is_none())
                class:sel=move || sel.get() == Some(id)
                role="button"
                tabindex="0"
                aria-label=label
                on:click=move |_| sel.set(Some(id))
                on:keydown=move |e: leptos::ev::KeyboardEvent| {
                    if e.key() == "Enter" || e.key() == " " {
                        e.prevent_default();
                        sel.set(Some(id));
                    }
                }
            >
                <title>{n.name}</title>
                <circle cx=sx(n) cy=sy(n) r="2.6" />
            </g>
        }
    };

    let constellation = move |c: &'static ConstellationDef| {
        let nodes: Vec<&'static NodeDef> = NODES.iter().filter(|n| n.c == c.id).collect();
        let lines = nodes
            .iter()
            .filter_map(|&n| {
                let r = node_by_id(n.requires?)?;
                let id = n.id;
                Some(view! {
                    <line x1=sx(r) y1=sy(r) x2=sx(n) y2=sy(n) class:on=move || g.read(|s| s.nodes.truthy(id)) />
                })
            })
            .collect_view();
        let stars = nodes.iter().map(|&n| star(n)).collect_view();
        view! {
            <section class="con">
                <div class="spread">
                    <h3>{c.name}</h3>
                    <span class="tiny dim">{c.blurb}</span>
                </div>
                <svg viewBox="0 0 100 42" role="group" aria-label=c.name>
                    {lines}
                    {stars}
                </svg>
            </section>
        }
    };

    // The detail box stays in place while the choice changes, so its live region is announced.
    let node = Memo::new(move |_| sel.get().and_then(node_by_id));
    let nid = move || node.get().map_or("", |n| n.id);
    let why = Memo::new(move |_| {
        let id = nid();
        g.read(|s| node_blocker(s, id))
    });
    let detail = view! {
        <Show
            when=move || node.with(Option::is_some)
            fallback=|| view! { <p class="small dim">"Choose a star to read it."</p> }
        >
            <div class="detail" aria-live="polite">
                <div class="spread">
                    <h3>{move || node.get().map(|n| n.name)}</h3>
                    <span class="num">
                        {move || {
                            let id = nid();
                            g.read(|s| {
                                if s.nodes.truthy(id) {
                                    "lit".to_string()
                                } else {
                                    format!("{} ★", js_number_to_string(node_cost(s, id)))
                                }
                            })
                        }}
                    </span>
                </div>
                <p class="small">{move || node.get().map(|n| n.desc)}</p>
                <Show when=move || nid() == "a.pole">
                    <p class="tiny dim">
                        {move || g.read(|s| {
                            let others = s.nodes.len().saturating_sub(usize::from(s.nodes.truthy("a.pole")));
                            format!("Needs {POLE_MIN_NODES} other stars lit ({others} now).")
                        })}
                    </p>
                </Show>
                <Show when=move || { let id = nid(); !g.read(|s| s.nodes.truthy(id)) }>
                    <div class="row">
                        <button
                            class:ready=move || why.with(Option::is_none)
                            disabled=move || why.with(Option::is_some)
                            on:click=move |_| {
                                let id = node.get_untracked().map_or("", |n| n.id);
                                g.cmd(Command::BuyNode { id: id.into() }, Src::Player);
                            }
                        >
                            "Light this star"
                        </button>
                        {move || why.get().map(|w| view! { <span class="tiny dim">{w}</span> })}
                    </div>
                </Show>
            </div>
        </Show>
    };

    view! {
        <div class="panel firmament-panel">
            <p class="small dim">
                "Stars bought with Starlight. They stay lit through every Dawn. "
                <span class="num">{lit}</span>
                " lit; you hold "
                <span class="num light">{move || format!("{} ★", fmt(g.read(|s| s.starlight)))}</span>
                "."
            </p>
            {CONSTELLATIONS.iter().map(constellation).collect_view()}
            {detail}
        </div>
    }
}
