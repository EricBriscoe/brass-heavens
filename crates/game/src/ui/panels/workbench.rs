//! Port of src/app/components/Workbench.svelte.

use crate::format::{fmt_l, fmt_time, js_to_fixed};
use crate::game::{Src, Store};
use crate::playtest::jnum;
use crate::ui::announce;
use brass_engine::actions::{draft_changed, validate_draft, vigil_broken};
use brass_engine::commands::{AutoSet, Command};
use brass_engine::content::economy::econ;
use brass_engine::content::halls::HALLS;
use brass_engine::content::spheres::SPHERES;
use brass_engine::decimal::{js_number_to_string as js, js_round};
use brass_engine::derived::{has, mounts_allowed, period, periods_list, primes_for, tempo};
use brass_engine::harmonist::{Goal, suggest_one_change};
use brass_engine::jsmath::{pow, string_to_number};
use brass_engine::live::{compile_hall, live};
use brass_engine::resonance::res_by_key;
use brass_engine::tuning::avg_per_beat;
use leptos::prelude::*;
use serde_json::{Value, json};

/// One sphere of the shown Hall, copied out of the state each tick.
#[derive(Clone, Debug, Default, PartialEq)]
struct Row {
    owned: bool,
    mounted: bool,
    draft_mounted: bool,
    gears: Vec<f64>,
    draft_gears: Vec<f64>,
}

/// The draft's numbers under the sphere list (absent in Fog or with nothing mounted).
#[derive(Clone, Debug, PartialEq)]
struct Summary {
    income: String,
    /// "Grand Conjunction every" and "Its chord", when two or more spheres are mounted.
    gc: Option<(String, String)>,
    res_count: usize,
    /// (text, not yet heard)
    chips: Vec<(String, bool)>,
}

#[component]
pub fn Workbench(#[prop(optional)] in_tab: bool) -> impl IntoView {
    let g = expect_context::<Store>();
    let rows = Memo::new(move |_| {
        let h = g.hall.get();
        g.read(|s| {
            s.halls[h]
                .spheres
                .iter()
                .map(|sp| Row {
                    owned: sp.owned,
                    mounted: sp.mounted,
                    draft_mounted: sp.draft_mounted,
                    gears: sp.gears.clone(),
                    draft_gears: sp.draft_gears.clone(),
                })
                .collect::<Vec<_>>()
        })
    });
    let fog = Memo::new(move |_| g.read(|s| s.vigil.as_deref() == Some("fog")));
    let vigil_still = Memo::new(move |_| g.read(|s| s.vigil.as_deref() == Some("still")));
    let reasons = Memo::new(move |_| g.read(validate_draft));
    let ok = move || reasons.with(Vec::is_empty);
    let broken = Memo::new(move |_| g.read(|s| vigil_broken(s, false)));
    let changed = Memo::new(move |_| g.read(draft_changed));
    let queued = Memo::new(move |_| g.read(|s| s.queued_engage));
    let periods = Memo::new(move |_| {
        let h = g.hall.get();
        g.read(|s| periods_list(s, h))
    });
    let harm_level = Memo::new(move |_| {
        g.read(|s| {
            if has(s, "a.harm3") {
                3usize
            } else if has(s, "a.harm2") {
                2
            } else if has(s, "a.harm1") {
                1
            } else {
                0
            }
        })
    });
    let mounted =
        Memo::new(move |_| rows.with(|r| r.iter().filter(|x| x.owned && x.draft_mounted).count()));
    let allowed = Memo::new(move |_| {
        let h = g.hall.get();
        g.read(|s| mounts_allowed(s, h))
    });
    let forfeit = Memo::new(move |_| {
        let h = g.hall.get();
        g.read(|s| {
            let lv = live(s);
            match lv.halls.iter().find(|x| x.hall == h) {
                Some(cur) if cur.c.full_l != f64::INFINITY && s.beat > 0.0 => {
                    (s.beat % cur.c.full_l) / cur.c.full_l
                }
                _ => 0.0,
            }
        })
    });
    let summary = Memo::new(move |_| {
        let h = g.hall.get();
        if fog.get() {
            return None;
        }
        g.read(|s| {
            let draft = compile_hall(s, h, true)?;
            let lv = live(s);
            let cur = lv.halls.iter().find(|x| x.hall == h);
            let d = avg_per_beat(&draft.c);
            let c = cur.map_or(f64::NEG_INFINITY, |c| avg_per_beat(&c.c));
            let income = if c == f64::NEG_INFINITY {
                String::new()
            } else {
                let r = pow(10.0, d - c);
                if (0.995..=1.005).contains(&r) {
                    "same as now".to_string()
                } else {
                    format!(
                        "×{} of now",
                        if r < 10.0 {
                            js_to_fixed(r, 2)
                        } else {
                            fmt_l(d - c)
                        }
                    )
                }
            };
            let t = tempo(s);
            let gc = (draft.c.n > 1).then(|| {
                let l = draft.c.full_l;
                let every = if l == f64::INFINITY {
                    "never".to_string()
                } else if t > 0.0 {
                    format!("{} beats, {}", js(l), fmt_time(l / t))
                } else {
                    format!("{} beats", js(l))
                };
                (every, fmt_l(draft.c.log_full))
            });
            let chips = draft
                .c
                .full_res_keys
                .iter()
                .map(|k| {
                    if s.codex.get(k).is_some_and(|r| r.discovered) {
                        (
                            res_by_key(k).map(|r| r.name.clone()).unwrap_or_default(),
                            false,
                        )
                    } else {
                        (format!("{k} (new)"), true)
                    }
                })
                .collect();
            Some(Summary {
                income,
                gc,
                res_count: draft.c.full_res_count,
                chips,
            })
        })
    });

    let suggestion = RwSignal::new(None::<String>);
    let goal = RwSignal::new("income");
    let max_cycle_min = RwSignal::new(Some(10.0));

    let cycle = move |i: usize, slot: usize, dir: i64| {
        let h = g.hall.get_untracked();
        let p = g.peek(|s| {
            let mut opts = vec![1.0];
            opts.extend(primes_for(s, h));
            let cur = s.halls[h].spheres[i].draft_gears[slot];
            let k = opts.iter().position(|&o| o == cur).map_or(-1, |k| k as i64);
            let len = opts.len() as i64;
            opts[((k + dir + len) % len) as usize]
        });
        g.cmd(Command::SetGear { h, i, slot, p }, Src::Player);
        suggestion.set(None);
    };
    let suggest = move |_| {
        g.ui("suggest", json!({}));
        let h = g.hall.get_untracked();
        let Some(r) = g.peek(|s| suggest_one_change(s, h)) else {
            suggestion.set(Some("No single change improves this draft.".into()));
            return;
        };
        g.cmd(
            Command::SetDraftPeriod {
                h,
                i: r.sphere,
                p: r.period,
            },
            Src::Player,
        );
        let text = format!(
            "Moved {} to period {}: about ×{} income.",
            SPHERES[r.sphere].name,
            js(r.period),
            js_to_fixed(r.gain, 2)
        );
        announce(&text);
        suggestion.set(Some(text));
    };
    let do_engage = move |_| {
        if g.cmd(Command::Engage, Src::Player) {
            announce("Engaged. A new Epoch begins.");
        }
    };
    let ask_harmonist = move |_| {
        let (gl, m) = (goal.get_untracked(), max_cycle_min.get_untracked());
        g.ui(
            "harmonist",
            json!({ "goal": gl, "maxCycleMin": m.map_or(Value::Null, jnum) }),
        );
        let budget = econ().harmonist_budget[harm_level.get_untracked()];
        let goal = if gl == "bright" {
            Goal::Bright
        } else {
            Goal::Income
        };
        let h = g.hall.get_untracked();
        g.harmonize(budget, goal, m.unwrap_or(0.0) * 60.0, false, Some(h));
    };

    let sphere_row = move |i: usize| {
        let row = Memo::new(move |_| rows.with(|r| r.get(i).cloned().unwrap_or_default()));
        let draft_p = Memo::new(move |_| row.with(|r| period(&r.draft_gears)));
        let sp = &SPHERES[i];
        let not_cut = move || {
            let p = draft_p.get();
            (!periods.with(|ps| ps.contains(&p))).then(|| {
                view! {
                    <option value=js(p) prop:selected=true>
                        {format!("{} (gear not cut)", js(p))}
                    </option>
                }
            })
        };
        let now_note = move || {
            row.with(|r| {
                let (live_p, draft_p) = (period(&r.gears), period(&r.draft_gears));
                if r.mounted && live_p != draft_p {
                    format!(" (now {})", js(live_p))
                } else {
                    String::new()
                }
            })
        };
        let gear = move |slot: usize| {
            let gv = move || row.with(|r| r.draft_gears.get(slot).copied().unwrap_or(1.0));
            view! {
                <button
                    class="gear"
                    class:empty=move || gv() == 1.0
                    on:click=move |_| cycle(i, slot, 1)
                    on:contextmenu=move |e: web_sys::MouseEvent| {
                        e.prevent_default();
                        cycle(i, slot, -1);
                    }
                    aria-label=move || {
                        let v = gv();
                        format!(
                            "Gear slot {}: {}. Activate to change.",
                            slot + 1,
                            if v == 1.0 { "empty".to_string() } else { format!("{}-gear", js(v)) },
                        )
                    }
                >
                    {move || {
                        let v = gv();
                        if v == 1.0 { "·".to_string() } else { js(v) }
                    }}
                </button>
            }
        };
        view! {
            <li class:off=move || !row.with(|r| r.draft_mounted)>
                <div class="spread">
                    <label class="row name">
                        <input
                            type="checkbox"
                            prop:checked=move || row.with(|r| r.draft_mounted)
                            on:change=move |_| {
                                g.cmd(Command::ToggleMount { h: g.hall.get_untracked(), i }, Src::Player);
                            }
                            disabled=move || { !row.with(|r| r.draft_mounted) && mounted.get() >= allowed.get() }
                        />
                        <span class="glyph" style:color=sp.color>
                            {sp.glyph}
                        </span>
                        <span>{sp.name}</span>
                    </label>
                    <select
                        aria-label=format!("{} period", sp.name)
                        on:change=move |e| {
                            let p = string_to_number(&event_target_value(&e));
                            g.cmd(Command::SetDraftPeriod { h: g.hall.get_untracked(), i, p }, Src::Player);
                        }
                    >
                        {not_cut}
                        <For
                            each=move || periods.get()
                            key=|p| p.to_bits()
                            children=move |p| {
                                view! {
                                    <option value=js(p) prop:selected=move || draft_p.get() == p>
                                        {js(p)}
                                    </option>
                                }
                            }
                        />
                    </select>
                </div>
                <div class="gears" role="group" aria-label=format!("{} gears", sp.name)>
                    <For
                        each=move || 0..row.with(|r| r.draft_gears.len())
                        key=|slot| *slot
                        children=gear
                    />
                    <span class="period dim small">
                        "= "
                        <span class="num">{move || js(draft_p.get())}</span>
                        {now_note}
                    </span>
                </div>
            </li>
        }
    };

    let summary_view = move || {
        summary.get().map(|sm| {
            let none = (sm.res_count == 0).then(|| view! { <li class="dim">"none"</li> });
            view! {
                <hr class="rule" />
                <div class="summary small stack">
                    <div class="spread">
                        <span class="dim">"Income"</span>
                        <span class="num">{sm.income}</span>
                    </div>
                    {sm
                        .gc
                        .map(|(every, chord)| {
                            view! {
                                <div class="spread">
                                    <span class="dim">"Grand Conjunction every"</span>
                                    <span class="num">{every}</span>
                                </div>
                                <div class="spread">
                                    <span class="dim">"Its chord"</span>
                                    <span class="num">{chord}</span>
                                </div>
                            }
                        })}
                    <div>
                        <span class="dim">{format!("Resonances ({})", sm.res_count)}</span>
                        <ul class="chips">
                            {sm
                                .chips
                                .into_iter()
                                .map(|(text, new)| {
                                    view! {
                                        <li class:new=new title=if new { "Not yet heard" } else { "" }>
                                            {text}
                                        </li>
                                    }
                                })
                                .collect_view()}
                            {none}
                        </ul>
                    </div>
                </div>
            }
        })
    };

    view! {
        <aside
            class=if in_tab { "panel workbench" } else { "bench panel workbench" }
            aria-labelledby="wb-title"
        >
            <div class="spread">
                <h2 id="wb-title">"Workbench"</h2>
                <span class="tiny dim">{move || HALLS[g.hall.get()].name}</span>
            </div>
            <p class="tiny dim">
                "Each slot holds a gear. A sphere's period is the product of its gears. Changes wait here until you engage them."
            </p>

            <ul class="spheres">
                <For
                    each=move || {
                        rows.with(|r| {
                            r.iter()
                                .enumerate()
                                .filter(|(_, x)| x.owned)
                                .map(|(i, _)| i)
                                .collect::<Vec<_>>()
                        })
                    }
                    key=|i| *i
                    children=sphere_row
                />
            </ul>

            {summary_view}

            <Show when=move || broken.get()>
                <p class="small warn">
                    "The running tuning breaks the Vigil’s rule, so its chords do not count toward the goal. Engage one that keeps it."
                </p>
            </Show>
            <Show when=move || !ok() && (changed.get() || vigil_still.get())>
                <ul class="reasons small warn">
                    {move || reasons.get().into_iter().map(|r| view! { <li>{r}</li> }).collect_view()}
                </ul>
            </Show>

            <div class="buttons">
                <button
                    class="primary"
                    class:ready=move || changed.get() && ok()
                    on:click=do_engage
                    disabled=move || !ok()
                    title=move || {
                        if changed.get() {
                            "Start the drafted tuning now"
                        } else {
                            "Start the same tuning again from beat 0, to time a Grand Conjunction"
                        }
                    }
                >
                    {move || if changed.get() { "Engage" } else { "Restart the cycle" }}
                </button>
                <button
                    on:click=move |_| {
                        let on = !g.peek(|s| s.queued_engage);
                        g.cmd(Command::QueueEngage { on }, Src::Player);
                    }
                    disabled=move || !changed.get() || !ok()
                    aria-pressed=move || if queued.get() { "true" } else { "false" }
                >
                    {move || {
                        if queued.get() {
                            "Waiting for the Grand Conjunction…"
                        } else {
                            "Engage at next Grand Conjunction"
                        }
                    }}
                </button>
                <Show when=move || changed.get()>
                    <button on:click=move |_| {
                        g.cmd(Command::ResetDraft, Src::Player);
                    }>"Discard draft"</button>
                </Show>
            </div>
            <Show when=move || { forfeit.get() > 0.02 && !queued.get() }>
                <p class="tiny dim">
                    {move || {
                        format!(
                            "{} now gives up the {}% of the cycle already turned.",
                            if changed.get() { "Engaging" } else { "Restarting" },
                            js(js_round(forfeit.get() * 100.0)),
                        )
                    }}
                </p>
            </Show>
            <Show when=move || vigil_still.get()>
                <p class="tiny warn">
                    {move || {
                        format!(
                            "The Still Hand: {} Engages left tonight.",
                            js(0f64.max(3.0 - g.read(|s| s.engages_this_night))),
                        )
                    }}
                </p>
            </Show>

            <Show when=move || !fog.get()>
                <hr class="rule" />
                <div class="buttons">
                    <button on:click=suggest>"Suggest one change"</button>
                    <Show when=move || { harm_level.get() > 0 }>
                        <button disabled=move || g.harmonist_busy.get() on:click=ask_harmonist>
                            {move || {
                                if g.harmonist_busy.get() {
                                    "The Harmonist is thinking…"
                                } else {
                                    "Ask the Harmonist"
                                }
                            }}
                        </button>
                    </Show>
                </div>
                <Show when=move || { harm_level.get() > 0 }>
                    <div class="row small harm">
                        <label>
                            "Aim for "
                            <select on:change=move |e| {
                                goal.set(if event_target_value(&e) == "bright" { "bright" } else { "income" })
                            }>
                                <option value="income" prop:selected=move || goal.get() == "income">
                                    "most income"
                                </option>
                                <option value="bright" prop:selected=move || goal.get() == "bright">
                                    "brightest chord"
                                </option>
                            </select>
                        </label>
                        <label>
                            "within "
                            <input
                                type="number"
                                min="1"
                                max="600"
                                value="10"
                                on:input=move |e| {
                                    let v = event_target_value(&e);
                                    max_cycle_min.set((!v.is_empty()).then(|| string_to_number(&v)));
                                }
                                style="width:4rem"
                            />
                            " min cycles"
                        </label>
                    </div>
                    <Show when=move || { harm_level.get() == 3 }>
                        <label class="row small">
                            <input
                                type="checkbox"
                                prop:checked=move || g.read(|s| s.auto.harmonist)
                                on:change=move |_| {
                                    let value = !g.peek(|s| s.auto.harmonist);
                                    g.cmd(Command::Auto(AutoSet::Harmonist(value)), Src::Player);
                                }
                            />
                            " Let the Harmonist retune and engage on its own"
                        </label>
                    </Show>
                </Show>
                {move || suggestion.get().map(|s| view! { <p class="small">{s}</p> })}
            </Show>
        </aside>
    }
}
