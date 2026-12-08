//! Port of src/app/components/Works.svelte.

use crate::format::{fmt, fmt_d, js_to_fixed};
use crate::game::{Src, Store};
use crate::helpers::{eta, rate_log};
use brass_engine::commands::{AutoSet, Command};
use brass_engine::content::economy::econ;
use brass_engine::content::halls::HALLS;
use brass_engine::content::spheres::SPHERES;
use brass_engine::decimal::{Decimal, js_number_to_string};
use brass_engine::derived::{
    BuyItem, blocker, cost_of, depth_cap, has, mass_of, primes_unlocked, tempo,
};
use brass_engine::state::GameState;
use leptos::prelude::*;

#[derive(Clone, Debug, PartialEq)]
struct Row {
    item: BuyItem,
    name: String,
    desc: String,
    max: bool,
}

fn first_night(s: &GameState) -> bool {
    s.dawns == 0.0 && s.precessions == 0.0
}

/// " (Glass)" for every Hall but the first.
fn hall_suffix(hall: usize) -> String {
    if hall == 0 {
        String::new()
    } else {
        format!(" ({})", HALLS[hall].name.replace("Hall of ", ""))
    }
}

fn blocker_visible(s: &GameState, hall: usize, i: usize) -> bool {
    let b = blocker(s, &BuyItem::Sphere { hall, sphere: i });
    b.as_deref() != Some("Not yet discovered") && !(first_night(s) && i == 1 && !s.works.mainspring)
}

fn rows(s: &GameState) -> Vec<Row> {
    let first = first_night(s);
    let mut out = Vec::new();
    if !s.works.mainspring {
        out.push(Row {
            item: BuyItem::Mainspring,
            name: "Mainspring".into(),
            desc: "Winds the machine: one beat a second without the crank.".into(),
            max: false,
        });
    }
    if s.works.mainspring
        && (!first || s.lumen.gte(Decimal::from(30.0)) || s.works.escapement > 0.0)
    {
        let t = tempo(s);
        out.push(Row {
            item: BuyItem::Escapement,
            name: format!(
                "Escapement {}",
                js_number_to_string(s.works.escapement + 1.0)
            ),
            desc: if s.works.escapement >= econ().escapement.max_level {
                "As fast as the escapement can go.".into()
            } else {
                format!(
                    "Tempo ×1.2 ({} → {} beats a second).",
                    js_to_fixed(t, 2),
                    js_to_fixed(t * 1.2, 2)
                )
            },
            max: true,
        });
    }
    for (hi, h) in s.halls.iter().enumerate() {
        if !h.owned {
            continue;
        }
        let Some(next) = h.spheres.iter().position(|x| !x.owned) else {
            continue;
        };
        if !blocker_visible(s, hi, next) {
            continue;
        }
        out.push(Row {
            item: BuyItem::Sphere {
                hall: hi,
                sphere: next,
            },
            name: format!("{} sphere{}", SPHERES[next].name, hall_suffix(hi)),
            desc: format!(
                "Mass {}. Joins the Workbench on a free period.",
                fmt(SPHERES[next].mass * HALLS[hi].mass_mult.map_or(1.0, |_| econ().gold_mass_mult))
            ),
            max: false,
        });
    }
    if s.works.depth < depth_cap(s) && (s.halls[0].spheres[1].owned || !first) {
        out.push(Row {
            item: BuyItem::Depth,
            name: format!("Train Depth {}", js_number_to_string(s.works.depth + 1.0)),
            desc: "One more gear slot on every sphere.".into(),
            max: false,
        });
    }
    if !primes_unlocked(s).contains(&3.0) && (s.works.depth >= 2.0 || !first) {
        out.push(Row {
            item: BuyItem::Prime3,
            name: "Gear cutter: 3".into(),
            desc: "Cut wheels of three. Opens the Fifth and the Twelfth.".into(),
            max: false,
        });
    }
    out
}

/// Whether the item can be bought now, and the note beside its buttons.
fn status(s: &GameState, item: &BuyItem) -> (bool, String) {
    let cost = cost_of(s, item);
    match blocker(s, item) {
        Some(why) => (false, why),
        None => (s.lumen.gte(cost), eta(s, cost, rate_log(s))),
    }
}

#[component]
pub fn Works() -> impl IntoView {
    let g = expect_context::<Store>();
    let rows = Memo::new(move |_| g.read(rows));
    let masses = Memo::new(move |_| {
        g.read(|s| {
            let mut out = Vec::new();
            for (hi, h) in s.halls.iter().enumerate() {
                for (i, x) in h.spheres.iter().enumerate() {
                    if h.owned && x.owned {
                        out.push((hi, i));
                    }
                }
            }
            out
        })
    });

    let row_view = move |row: Row| {
        let item = row.item;
        let this = move || rows.with(|r| r.iter().find(|x| x.item == item).cloned());
        let st = Memo::new(move |_| g.read(|s| status(s, &item)));
        let can = move || st.with(|x| x.0);
        let cost = move || {
            let c = g.read(|s| cost_of(s, &item));
            if c.e.is_finite() {
                fmt_d(c)
            } else {
                "—".into()
            }
        };
        view! {
            <li>
                <div class="spread">
                    <h3>{move || this().map(|r| r.name).unwrap_or_default()}</h3>
                    <span class="num" class:light=can>{cost}</span>
                </div>
                <p class="small dim">{move || this().map(|r| r.desc).unwrap_or_default()}</p>
                <div class="row">
                    <button
                        class:ready=can
                        disabled=move || !can()
                        on:click=move |_| {
                            g.cmd(Command::Buy { item }, Src::Player);
                        }
                    >
                        "Buy"
                    </button>
                    {row.max.then(|| view! {
                        <button
                            disabled=move || !can()
                            on:click=move |_| {
                                g.cmd(Command::BuyMax { item }, Src::Player);
                            }
                        >
                            "Buy all"
                        </button>
                    })}
                    <span class="tiny dim">{move || st.with(|x| x.1.clone())}</span>
                </div>
            </li>
        }
    };

    let mass_view = move |(hall, i): (usize, usize)| {
        let item = BuyItem::Mass { hall, sphere: i };
        let st = Memo::new(move |_| g.read(|s| status(s, &item)));
        let can = move || st.with(|x| x.0);
        let sp = &SPHERES[i];
        let level = move || {
            g.read(|s| {
                format!(
                    "level {}, mass {}",
                    js_number_to_string(s.halls[hall].spheres[i].mass_level),
                    fmt(mass_of(s, hall, i))
                )
            })
        };
        view! {
            <li class="mass">
                <div class="spread">
                    <span>
                        <span class="glyph" style:color=sp.color>{sp.glyph}</span>
                        {format!(" {}{} ", sp.name, hall_suffix(hall))}
                        <span class="dim small">{level}</span>
                    </span>
                </div>
                <div class="row">
                    <button
                        class:ready=can
                        disabled=move || !can()
                        on:click=move |_| {
                            g.cmd(Command::Buy { item }, Src::Player);
                        }
                    >
                        "+1 level for "
                        <span class="num">{move || fmt_d(g.read(|s| cost_of(s, &item)))}</span>
                    </button>
                    <button
                        disabled=move || !can()
                        on:click=move |_| {
                            g.cmd(Command::BuyMax { item }, Src::Player);
                        }
                    >
                        "Buy all"
                    </button>
                    <span class="tiny dim">{move || st.with(|x| x.1.clone())}</span>
                </div>
            </li>
        }
    };

    let auto_toggle = move |set: fn(bool) -> AutoSet, cur: fn(&GameState) -> bool| {
        let v = !g.peek(cur);
        g.cmd(Command::Auto(set(v)), Src::Player);
    };

    view! {
        <div class="panel stack works-panel">
            <ul class="list">
                <For each=move || rows.get() key=|r| r.item children=row_view />
            </ul>

            <Show when=move || masses.with(|m| !m.is_empty()) && g.read(|s| s.works.mainspring)>
                <div class="spread mt">
                    <h2>"Mass"</h2>
                    <Show when=move || masses.with(|m| m.len() > 1)>
                        <button on:click=move |_| {
                            g.cmd(Command::BuyAllMass, Src::Player);
                        }>"Buy all mass"</button>
                    </Show>
                </div>
                <p class="tiny dim">
                    {move || {
                        let every = if g.read(|s| has(s, "f.assay")) { 20 } else { 25 };
                        format!(
                            "A lone sphere earns its mass every beat, on average. Mass doubles every {every} levels."
                        )
                    }}
                </p>
                <Show when=move || g.read(|s| has(s, "a.apprentice"))>
                    <label class="row small">
                        <input
                            type="checkbox"
                            prop:checked=move || g.read(|s| s.auto.mass)
                            on:change=move |_| auto_toggle(AutoSet::Mass, |s| s.auto.mass)
                        />
                        " The Apprentice buys mass (only while a level costs a quarter of your Lumen or less)"
                    </label>
                </Show>
                <Show when=move || g.read(|s| has(s, "a.journeyman"))>
                    <label class="row small">
                        <input
                            type="checkbox"
                            prop:checked=move || g.read(|s| s.auto.works)
                            on:change=move |_| auto_toggle(AutoSet::Works, |s| s.auto.works)
                        />
                        " The Journeyman buys spheres, escapements, depth and wheels"
                    </label>
                </Show>
                <ul class="list">
                    <For each=move || masses.get() key=|m| m.0 * 100 + m.1 children=mass_view />
                </ul>
            </Show>
        </div>
    }
}
