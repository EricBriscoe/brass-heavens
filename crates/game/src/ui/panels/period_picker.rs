//! A sphere's period on the Workbench. ◀ and ▶ (or the arrow keys) step through the periods that
//! can be cut; the number opens the whole list, where each period shows what it would ring with the
//! rest of the draft. A period, and a step button, is green if it would raise the draft's income
//! and red if it would lower it; listed periods also carry ▲ or ▼, and the steps a tooltip. A period
//! the draft could not be engaged with is greyed, but can still be chosen.
//! Every change rings the new chord.

use crate::format::income_change;
use crate::game::{Src, Store};
use brass_engine::actions::period_allowed;
use brass_engine::commands::Command;
use brass_engine::content::spheres::SPHERES;
use brass_engine::decimal::js_number_to_string as js;
use brass_engine::derived::{period, period_rings};
use brass_engine::jsmath::pow;
use brass_engine::live::draft_period_gains;
use brass_engine::state::GameState;
use leptos::html::{Button, Div, Ul};
use leptos::prelude::*;
use std::cmp::Ordering;
use wasm_bindgen::JsCast;

/// One period in the open list.
#[derive(Clone, Debug, PartialEq)]
struct Choice {
    p: f64,
    /// The sphere runs on this period right now.
    now: bool,
    /// (ratio, the other sphere, not yet discovered); None in the Fog, which allows no preview.
    rings: Option<Vec<(String, usize, bool)>>,
    /// Whether this period would raise (Greater) or lower (Less) the draft's income; None in the
    /// Fog, for the draft's own period, or for a sphere not mounted in the draft.
    change: Option<Ordering>,
    /// False when the draft could not be engaged with this period (shared, or barred by the Vigil).
    allowed: bool,
}

impl Choice {
    /// e.g. "2, now, rings 3:2 with Tin, rings 2:1 with Iron (new)".
    fn label(&self) -> String {
        let mut out = js(self.p);
        if self.now {
            out.push_str(", now");
        }
        out.push_str(change_words(self.change, self.allowed));
        for (key, j, new) in self.rings.iter().flatten() {
            out.push_str(&format!(", rings {key} with {}", SPHERES[*j].name));
            if *new {
                out.push_str(" (new)");
            }
        }
        out
    }
}

/// Whether each of `ps` would raise (Greater) or lower (Less) the draft's income with sphere `i`
/// on it; None when about the same, when `i` is not in the draft, or when another sphere is on it.
fn changes(s: &GameState, h: usize, i: usize, ps: &[f64]) -> Vec<Option<Ordering>> {
    draft_period_gains(s, h, i, ps)
        .into_iter()
        .map(|d| income_change(pow(10.0, d?)))
        .collect()
}

/// ", more income", ", less income" or ", cannot be engaged" for a screen reader.
fn change_words(c: Option<Ordering>, allowed: bool) -> &'static str {
    match c {
        _ if !allowed => ", cannot be engaged",
        Some(Ordering::Greater) => ", more income",
        Some(Ordering::Less) => ", less income",
        _ => "",
    }
}

/// A step button's tooltip, so the colour is not the only sign.
fn change_title(c: Option<Ordering>, allowed: bool) -> Option<&'static str> {
    match c {
        _ if !allowed => Some("Cannot be engaged"),
        Some(Ordering::Greater) => Some("More income"),
        Some(Ordering::Less) => Some("Less income"),
        _ => None,
    }
}

#[component]
pub fn PeriodPicker(
    i: usize,
    periods: Memo<Vec<f64>>,
    /// Changes whenever the draft's income might: the Hall, the compile version, and the Fog.
    income_key: Memo<(usize, u64, bool)>,
) -> impl IntoView {
    let g = expect_context::<Store>();
    let sp = &SPHERES[i];
    let id = StoredValue::new(crate::ui::uid("period"));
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
    // What one step would do to the draft's income (nothing shown in the Fog). Worked out again
    // only when the draft's income might have changed, not on every tick.
    // A step to a period the draft could not be engaged with is greyed (but still allowed, as a
    // swap of two spheres' periods passes through one).
    let steps = Memo::new(move |_| {
        let (h, _, fog) = income_key.get();
        let (a, b) = (shorter(), longer());
        let ok = |p: Option<f64>| p.is_none_or(|p| g.peek(|s| period_allowed(s, h, i, p)));
        let allowed = (ok(a), ok(b));
        if fog {
            return ((None, allowed.0), (None, allowed.1));
        }
        let ps: Vec<f64> = [a, b].into_iter().flatten().collect();
        let mut cs = g.peek(|s| changes(s, h, i, &ps)).into_iter();
        let ca = a.and_then(|_| cs.next().flatten()).filter(|_| allowed.0);
        let cb = b.and_then(|_| cs.next().flatten()).filter(|_| allowed.1);
        ((ca, allowed.0), (cb, allowed.1))
    });
    let shorter_step = Memo::new(move |_| steps.get().0);
    let longer_step = Memo::new(move |_| steps.get().1);

    let open = RwSignal::new(false);
    let active = RwSignal::new(0usize);
    let wrap = NodeRef::<Div>::new();
    let value = NodeRef::<Button>::new();
    let list = NodeRef::<Ul>::new();

    // What each listed period would do to the draft's income, while the list is open.
    let list_changes = Memo::new(move |_| {
        if !open.get() {
            return Vec::new();
        }
        let (h, _, fog) = income_key.get();
        let cur = draft_p.get();
        let ps = periods.get();
        if fog {
            return vec![None; ps.len()];
        }
        let mut cs = g.peek(|s| changes(s, h, i, &ps));
        if let Some(k) = ps.iter().position(|&p| p == cur) {
            cs[k] = None;
        }
        cs
    });
    let choices = Memo::new(move |_| {
        if !open.get() {
            return Vec::new();
        }
        let cs = list_changes.get();
        let h = g.hall.get();
        let now = live_p.get();
        let ps = periods.get();
        g.read(|s| {
            let fog = s.vigil.as_deref() == Some("fog");
            ps.iter()
                .zip(cs.into_iter().chain(std::iter::repeat(None)))
                .map(|(&p, change)| {
                    let allowed = period_allowed(s, h, i, p);
                    Choice {
                        p,
                        now: now == Some(p),
                        change: change.filter(|_| allowed),
                        allowed,
                        rings: (!fog).then(|| {
                            period_rings(s, h, i, p)
                                .into_iter()
                                .map(|r| (r.key, r.with, r.new))
                                .collect()
                        }),
                    }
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
    let option_id = move |k: usize| id.with_value(|id| format!("{id}-{k}"));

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
    // A press anywhere outside the picker closes the list. (Safari and iOS do not move focus to a
    // clicked button, or anywhere on a tap, so focus alone cannot tell.)
    let outside = window_event_listener(leptos::ev::pointerdown, move |e| {
        if !open.get_untracked() {
            return;
        }
        let inside = match (wrap.get_untracked(), e.target()) {
            (Some(w), Some(t)) => t
                .dyn_into::<web_sys::Node>()
                .is_ok_and(|n| w.contains(Some(&n))),
            _ => false,
        };
        if !inside {
            open.set(false);
        }
    });
    on_cleanup(move || outside.remove());
    // Focus leaving the picker (Tab, a click elsewhere) closes the list too.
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

    let ring_views = move |rings: Option<Vec<(String, usize, bool)>>| {
        let Some(rings) = rings else {
            return ().into_any();
        };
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
                aria-label=move || {
                    let (c, ok) = shorter_step.get();
                    format!("Shorter{}", change_words(c, ok))
                }
                title=move || {
                    let (c, ok) = shorter_step.get();
                    change_title(c, ok)
                }
                class:better=move || shorter_step.get().0 == Some(Ordering::Greater)
                class:worse=move || shorter_step.get().0 == Some(Ordering::Less)
                class:invalid=move || !shorter_step.get().1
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
                // While open, keep focus in the list, so this press closes it rather than reopening.
                on:mousedown=move |e: web_sys::MouseEvent| {
                    if open.get_untracked() {
                        e.prevent_default();
                    }
                }
                on:click=move |_| if open.get_untracked() { close() } else { show() }
                on:keydown=on_value_key
            >
                {move || js(draft_p.get())}
            </button>
            <button
                class="step"
                aria-label=move || {
                    let (c, ok) = longer_step.get();
                    format!("Longer{}", change_words(c, ok))
                }
                title=move || {
                    let (c, ok) = longer_step.get();
                    change_title(c, ok)
                }
                class:better=move || longer_step.get().0 == Some(Ordering::Greater)
                class:worse=move || longer_step.get().0 == Some(Ordering::Less)
                class:invalid=move || !longer_step.get().1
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
                    on:mousedown=|e: web_sys::MouseEvent| e.prevent_default()
                >
                    {move || {
                        choices
                            .get()
                            .into_iter()
                            .enumerate()
                            .map(|(k, c)| {
                                let (p, label, now) = (c.p, c.label(), c.now);
                                let (change, allowed) = (c.change, c.allowed);
                                view! {
                                    <li
                                        role="option"
                                        id=option_id(k)
                                        aria-label=label
                                        aria-selected=move || {
                                            if draft_p.get() == p { "true" } else { "false" }
                                        }
                                        class:active=move || active.get() == k
                                        class:better=change == Some(Ordering::Greater)
                                        class:worse=change == Some(Ordering::Less)
                                        class:invalid=!allowed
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
                                        <span class="trend" aria-hidden="true">
                                            {match change {
                                                Some(Ordering::Greater) => "▲",
                                                Some(Ordering::Less) => "▼",
                                                _ => "",
                                            }}
                                        </span>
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
