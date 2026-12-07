//! A sphere's period on the Workbench. ◀ and ▶ (or the arrow keys) step through the periods that
//! can be cut; the number opens the whole list, where each period shows what it would ring with the
//! rest of the draft. Every change rings the new chord.

use crate::game::{Src, Store};
use brass_engine::commands::Command;
use brass_engine::content::spheres::SPHERES;
use brass_engine::decimal::js_number_to_string as js;
use brass_engine::derived::{period, period_rings};
use leptos::html::{Button, Div, Ul};
use leptos::prelude::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use wasm_bindgen::JsCast;

/// One period in the open list.
#[derive(Clone, Debug, PartialEq)]
struct Choice {
    p: f64,
    /// The sphere runs on this period right now.
    now: bool,
    /// (ratio, the other sphere, not yet discovered)
    rings: Vec<(String, usize, bool)>,
}

impl Choice {
    /// e.g. "2, now, rings 3:2 with Tin, rings 2:1 with Iron (new)".
    fn label(&self) -> String {
        let mut out = js(self.p);
        if self.now {
            out.push_str(", now");
        }
        for (key, j, new) in &self.rings {
            out.push_str(&format!(", rings {key} with {}", SPHERES[*j].name));
            if *new {
                out.push_str(" (new)");
            }
        }
        out
    }
}

static PICKERS: AtomicUsize = AtomicUsize::new(0);

#[component]
pub fn PeriodPicker(i: usize, periods: Memo<Vec<f64>>) -> impl IntoView {
    let g = expect_context::<Store>();
    let sp = &SPHERES[i];
    let id = PICKERS.fetch_add(1, Ordering::Relaxed);
    let draft_p = Memo::new(move |_| {
        let h = g.hall.get();
        g.read(|s| period(&s.halls[h].spheres[i].draft_gears))
    });
    let live_p = Memo::new(move |_| {
        let h = g.hall.get();
        g.read(|s| {
            let x = &s.halls[h].spheres[i];
            x.mounted.then(|| period(&x.gears))
        })
    });
    // The nearest listed periods below and above the draft's (which may not be listed itself).
    let shorter = move || periods.with(|ps| ps.iter().rev().find(|&&p| p < draft_p.get()).copied());
    let longer = move || periods.with(|ps| ps.iter().find(|&&p| p > draft_p.get()).copied());

    let open = RwSignal::new(false);
    let active = RwSignal::new(0usize);
    let wrap = NodeRef::<Div>::new();
    let value = NodeRef::<Button>::new();
    let list = NodeRef::<Ul>::new();

    let choices = Memo::new(move |_| {
        if !open.get() {
            return Vec::new();
        }
        let h = g.hall.get();
        let now = live_p.get();
        let ps = periods.get();
        g.read(|s| {
            ps.iter()
                .map(|&p| Choice {
                    p,
                    now: now == Some(p),
                    rings: period_rings(s, h, i, p)
                        .into_iter()
                        .map(|r| (r.key, r.with, r.new))
                        .collect(),
                })
                .collect::<Vec<_>>()
        })
    });

    let set = move |p: f64| {
        if p == draft_p.get_untracked() {
            return;
        }
        let h = g.hall.get_untracked();
        if g.cmd(Command::SetDraftPeriod { h, i, p }, Src::Player) {
            g.audition(Some(i));
        }
    };
    let close = move || {
        open.set(false);
        if let Some(b) = value.get_untracked() {
            let _ = b.focus();
        }
    };
    let show = move || {
        let p = draft_p.get_untracked();
        let k = periods.with_untracked(|ps| {
            ps.iter()
                .position(|&x| x == p)
                .or_else(|| ps.iter().position(|&x| x > p))
                .unwrap_or(ps.len().saturating_sub(1))
        });
        active.set(k);
        open.set(true);
    };
    let option_id = move |k: usize| format!("period-{id}-{k}");

    // Opening moves focus into the list; the active option stays in view.
    Effect::new(move |_| {
        if let Some(ul) = list.get() {
            let _ = ul.focus();
        }
    });
    Effect::new(move |_| {
        let k = active.get();
        let (Some(ul), true) = (list.get(), open.get()) else {
            return;
        };
        let Some(li) = ul
            .query_selector(&format!("#{}", option_id(k)))
            .ok()
            .flatten()
            .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
        else {
            return;
        };
        let (top, bottom) = (li.offset_top(), li.offset_top() + li.offset_height());
        if top < ul.scroll_top() {
            ul.set_scroll_top(top);
        } else if bottom > ul.scroll_top() + ul.client_height() {
            ul.set_scroll_top(bottom - ul.client_height());
        }
    });

    let on_value_key = move |e: web_sys::KeyboardEvent| {
        let step = match e.key().as_str() {
            "ArrowLeft" | "ArrowDown" => shorter(),
            "ArrowRight" | "ArrowUp" => longer(),
            _ => return,
        };
        e.prevent_default();
        if let Some(p) = step {
            set(p);
        }
    };
    let on_list_key = move |e: web_sys::KeyboardEvent| {
        let n = periods.with_untracked(Vec::len);
        let k = active.get_untracked();
        match e.key().as_str() {
            "ArrowDown" => active.set((k + 1).min(n.saturating_sub(1))),
            "ArrowUp" => active.set(k.saturating_sub(1)),
            "Home" => active.set(0),
            "End" => active.set(n.saturating_sub(1)),
            "Enter" => {
                if let Some(p) = periods.with_untracked(|ps| ps.get(k).copied()) {
                    set(p);
                }
                close();
            }
            "Escape" => {
                e.stop_propagation();
                close();
            }
            "Tab" => {
                open.set(false);
                return;
            }
            " " => {}
            _ => return,
        }
        e.prevent_default();
    };
    // Focus leaving the picker (a click elsewhere, Tab) closes the list.
    let on_focus_out = move |e: web_sys::FocusEvent| {
        let inside = match (wrap.get_untracked(), e.related_target()) {
            (Some(w), Some(t)) => t
                .dyn_into::<web_sys::Node>()
                .is_ok_and(|n| w.contains(Some(&n))),
            _ => false,
        };
        if !inside {
            open.set(false);
        }
    };

    let ring_views = move |rings: Vec<(String, usize, bool)>| {
        if rings.is_empty() {
            return view! { <span class="dim">"–"</span> }.into_any();
        }
        rings
            .into_iter()
            .enumerate()
            .map(|(n, (key, j, new))| {
                let other = &SPHERES[j];
                view! {
                    {(n > 0).then_some(" · ")}
                    <span class="ring" class:new=new>
                        {key}
                        " "
                        <span class="glyph" style:color=other.color>
                            {other.glyph}
                        </span>
                        {new.then_some(" new")}
                    </span>
                }
            })
            .collect_view()
            .into_any()
    };

    view! {
        <div
            class="picker"
            role="group"
            aria-label=format!("{} period", sp.name)
            node_ref=wrap
            on:focusout=on_focus_out
        >
            <button
                class="step"
                aria-label="Shorter"
                disabled=move || shorter().is_none()
                on:click=move |_| {
                    if let Some(p) = shorter() {
                        set(p);
                    }
                }
            >
                "◀"
            </button>
            <button
                class="value num"
                aria-haspopup="listbox"
                aria-expanded=move || if open.get() { "true" } else { "false" }
                node_ref=value
                on:click=move |_| if open.get_untracked() { open.set(false) } else { show() }
                on:keydown=on_value_key
            >
                {move || js(draft_p.get())}
            </button>
            <button
                class="step"
                aria-label="Longer"
                disabled=move || longer().is_none()
                on:click=move |_| {
                    if let Some(p) = longer() {
                        set(p);
                    }
                }
            >
                "▶"
            </button>
            <Show when=move || open.get()>
                <ul
                    class="picker-list"
                    role="listbox"
                    tabindex="-1"
                    aria-label=format!("{} periods", sp.name)
                    aria-activedescendant=move || option_id(active.get())
                    node_ref=list
                    on:keydown=on_list_key
                >
                    {move || {
                        choices
                            .get()
                            .into_iter()
                            .enumerate()
                            .map(|(k, c)| {
                                let (p, label, now) = (c.p, c.label(), c.now);
                                view! {
                                    <li
                                        role="option"
                                        id=option_id(k)
                                        aria-label=label
                                        aria-selected=move || {
                                            if draft_p.get() == p { "true" } else { "false" }
                                        }
                                        class:active=move || active.get() == k
                                        on:mousemove=move |_| {
                                            if active.get_untracked() != k {
                                                active.set(k);
                                            }
                                        }
                                        on:click=move |_| {
                                            set(p);
                                            close();
                                        }
                                    >
                                        <span class="p num">{js(p)}</span>
                                        <span class="now">{now.then_some("now")}</span>
                                        <span class="rings">{ring_views(c.rings)}</span>
                                    </li>
                                }
                            })
                            .collect_view()
                    }}
                </ul>
            </Show>
        </div>
    }
}
