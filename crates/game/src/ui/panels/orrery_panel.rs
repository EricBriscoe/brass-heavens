//! Port of src/app/components/OrreryPanel.svelte.

use crate::browser;
use crate::format::{fmt_l, fmt_time};
use crate::game::Store;
use crate::helpers::{reduced_motion, seconds};
use crate::render::orrery::OrreryRenderer;
use crate::render::plate::engrave_plate;
use brass_engine::comets::upcoming_comets;
use brass_engine::content::economy::econ;
use brass_engine::content::halls::HALLS;
use brass_engine::content::spheres::SPHERES;
use brass_engine::decimal::js_number_to_string as js;
use brass_engine::derived::{comet_window_sec, comets_on, tempo};
use brass_engine::live::live;
use brass_engine::state::GameEvent;
use leptos::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use wasm_bindgen::JsCast;

#[derive(Clone, Debug, PartialEq)]
struct Tip {
    x: f64,
    y: f64,
    text: String,
}

/// A coordinate of a pointer event as the browser reports it (fractional, unlike web-sys's i32).
fn client(e: &web_sys::PointerEvent, key: &str) -> f64 {
    js_sys::Reflect::get(e, &key.into())
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0)
}

/// Turn a canvas into a PNG and offer it as a download.
fn download_png(cv: &web_sys::HtmlCanvasElement, name: impl FnOnce() -> String + 'static) {
    let cb = wasm_bindgen::closure::Closure::once_into_js(move |blob: wasm_bindgen::JsValue| {
        let Ok(blob) = blob.dyn_into::<web_sys::Blob>() else {
            return;
        };
        let Ok(url) = web_sys::Url::create_object_url_with_blob(&blob) else {
            return;
        };
        let Ok(a) = browser::document().create_element("a") else {
            return;
        };
        let a: web_sys::HtmlAnchorElement = a.unchecked_into();
        a.set_href(&url);
        a.set_download(&name());
        a.click();
        set_timeout(
            move || {
                let _ = web_sys::Url::revoke_object_url(&url);
            },
            std::time::Duration::from_millis(5000),
        );
    });
    let _ = cv.to_blob_with_type(cb.unchecked_ref(), "image/png");
}

#[component]
pub fn OrreryPanel() -> impl IntoView {
    let g = expect_context::<Store>();
    let canvas = NodeRef::<leptos::html::Canvas>::new();
    let renderer: Rc<RefCell<Option<OrreryRenderer>>> = Rc::default();
    let tip = RwSignal::new(None::<Tip>);
    let alive = Arc::new(AtomicBool::new(true));

    let intro = Memo::new(move |_| g.read(|s| !s.works.mainspring && s.dawns == 0.0));
    let t = Memo::new(move |_| g.read(tempo));
    let has_hl = Memo::new(move |_| {
        let hall = g.hall.get();
        g.read(|s| live(s).halls.iter().any(|h| h.hall == hall))
    });
    let to_gc = Memo::new(move |_| {
        let hall = g.hall.get();
        g.read(|s| {
            let lv = live(s);
            let hl = lv.halls.iter().find(|h| h.hall == hall)?;
            (hl.c.full_l != f64::INFINITY && hl.c.n > 1)
                .then(|| hl.c.full_l - (s.beat % hl.c.full_l))
        })
    });
    let owned_halls = Memo::new(move |_| {
        g.read(|s| {
            s.halls
                .iter()
                .enumerate()
                .filter(|(_, h)| h.owned)
                .map(|(i, _)| i)
                .collect::<Vec<_>>()
        })
    });
    let comets = Memo::new(move |_| {
        g.read(|s| {
            if !comets_on(s) {
                return None;
            }
            let when = upcoming_comets(s, 2)
                .iter()
                .map(|c| {
                    if c.start <= s.clock {
                        "now".to_string()
                    } else {
                        fmt_time(c.start - s.clock)
                    }
                })
                .collect::<Vec<_>>()
                .join(" and ");
            let tail = format!(
                ", each for {} s{}",
                js(comet_window_sec(s)),
                if s.comet_hit {
                    ". This one is caught."
                } else {
                    ""
                }
            );
            Some((when, tail))
        })
    });
    let lead_max = move || 1f64.max((t.get() * econ().crank_lead_sec).ceil());
    let ahead = Memo::new(move |_| !intro.get() && g.read(|s| s.crank_lead) >= lead_max());
    let mainspring = Memo::new(move |_| g.read(|s| s.works.mainspring));
    let brightest =
        Memo::new(move |_| g.read(|s| (s.brightest > f64::NEG_INFINITY).then_some(s.brightest)));
    let vigil = Memo::new(move |_| g.read(|s| s.vigil.clone().filter(|v| !v.is_empty())));
    let chimes = Memo::new(move |_| {
        let hall = g.hall.get();
        g.read(|s| {
            let lv = live(s);
            let Some(hl) = lv.halls.iter().find(|h| h.hall == hall) else {
                return Vec::new();
            };
            let t = tempo(s);
            hl.c.periods
                .iter()
                .enumerate()
                .map(|(i, &p)| {
                    let left = p - (s.beat % p);
                    let secs = if t > 0.0 {
                        format!(", {}", seconds(left, t))
                    } else {
                        String::new()
                    };
                    (
                        SPHERES[hl.idx[i]].name,
                        js(p),
                        format!("in {} beats{secs}", js(left)),
                    )
                })
                .collect::<Vec<_>>()
        })
    });

    // The frame loop and the syzygy ring, from mount until the panel goes away.
    {
        let renderer = renderer.clone();
        let alive = alive.clone();
        canvas.on_load(move |cv| {
            *renderer.borrow_mut() = OrreryRenderer::new(cv);
            let on_ev = renderer.clone();
            let ev_alive = alive.clone();
            g.on_event(move |e| {
                if ev_alive.load(Ordering::Relaxed)
                    && matches!(e, GameEvent::Syzygy { .. })
                    && let Ok(mut r) = on_ev.try_borrow_mut()
                    && let Some(r) = r.as_mut()
                {
                    r.syzygy(browser::perf_now());
                }
            });
            browser::every_frame(move |now| {
                if !alive.load(Ordering::Relaxed) || crate::game::crashed() {
                    return false;
                }
                if let Ok(mut r) = renderer.try_borrow_mut()
                    && let Some(r) = r.as_mut()
                {
                    let hall = g.hall.get_untracked();
                    g.peek(|s| r.draw(s, hall, now, reduced_motion(s)));
                }
                true
            });
        });
    }
    {
        let alive = alive.clone();
        on_cleanup(move || alive.store(false, Ordering::Relaxed));
    }

    let on_move = {
        let renderer = renderer.clone();
        move |e: web_sys::PointerEvent| {
            let Some(cv) = canvas.get_untracked() else {
                return;
            };
            let r = cv.get_bounding_client_rect();
            let (x, y) = (
                client(&e, "clientX") - r.left(),
                client(&e, "clientY") - r.top(),
            );
            let k = renderer
                .borrow()
                .as_ref()
                .and_then(|rr| g.peek(|s| rr.star_at(s, x, y)));
            let Some(k) = k else {
                tip.set(None);
                return;
            };
            let text = g.peek(|s| {
                let st = &s.stars[k];
                format!(
                    "Night {}: a chord of {} from periods {}",
                    js(st.night),
                    fmt_l(st.log_bright),
                    st.periods
                        .iter()
                        .map(|p| js(*p))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            });
            tip.set(Some(Tip { x, y, text }));
        }
    };

    let engrave = move |_| {
        let hall = g.hall.get_untracked();
        let Some(cv) = g.peek(|s| engrave_plate(s, hall)) else {
            return;
        };
        download_png(&cv, move || {
            format!("brass-heavens-night-{}.png", js(g.peek(|s| s.night)))
        });
    };

    let readout_gc = move || {
        if intro.get() {
            return None;
        }
        let gc = to_gc.get()?;
        let t = t.get();
        let when = if t > 0.0 {
            fmt_time(gc / t)
        } else {
            format!("{} beats", js(gc))
        };
        Some(view! {
            <p>
                <span class="dim">"Grand Conjunction in"</span>
                " "
                <span class="num light">{when}</span>
            </p>
        })
    };

    view! {
        <section class="orrery" aria-label="The orrery">
            <canvas
                node_ref=canvas
                aria-hidden="true"
                on:pointermove=on_move
                on:pointerleave=move |_| tip.set(None)
            ></canvas>
            {move || {
                tip.get()
                    .map(|tp| {
                        view! {
                            <div
                                class="tip small"
                                style:left=format!("{}px", js(tp.x + 12.0))
                                style:top=format!("{}px", js(tp.y + 12.0))
                            >
                                {tp.text}
                            </div>
                        }
                    })
            }}

            <Show when=move || owned_halls.with(|v| v.len() > 1)>
                <div class="halls" role="tablist" aria-label="Halls">
                    <For
                        each=move || owned_halls.get()
                        key=|h| *h
                        children=move |h| {
                            view! {
                                <button
                                    role="tab"
                                    aria-selected=move || if g.hall.get() == h { "true" } else { "false" }
                                    on:click=move |_| g.hall.set(h)
                                >
                                    {HALLS[h].name.replace("Hall of ", "")}
                                </button>
                            }
                        }
                    />
                </div>
            </Show>

            <div class="readout">
                <Show when=move || intro.get() fallback=readout_gc>
                    <p class="intro">"Turn the crank."</p>
                </Show>
                {move || {
                    comets
                        .get()
                        .map(|(when, tail)| {
                            view! {
                                <p class="small">
                                    <span class="dim">"Comets in"</span>
                                    " "
                                    <span class="num light">{when}</span>
                                    " "
                                    <span class="dim">{tail}</span>
                                </p>
                            }
                        })
                }}
                {move || {
                    brightest
                        .get()
                        .filter(|_| !intro.get())
                        .map(|b| {
                            view! {
                                <p class="small">
                                    <span class="dim">"Brightest chord tonight"</span>
                                    " "
                                    <span class="num">{fmt_l(b)}</span>
                                </p>
                            }
                        })
                }}
                {move || vigil.get().map(|v| view! { <p class="small warn">{format!("Vigil: {v}")}</p> })}
            </div>

            <div class="controls">
                // Never disabled: spam presses past the lead free-wheel, and a disabled button would drop keyboard focus mid-spam.
                <button
                    class="crank"
                    class:big=move || intro.get()
                    class:ahead=move || ahead.get()
                    on:click=move |e: web_sys::MouseEvent| g.crank_press(e.time_stamp(), e.is_trusted())
                    on:keydown=move |e: web_sys::KeyboardEvent| {
                        if e.repeat() && (e.key() == "Enter" || e.key() == " ") {
                            e.prevent_default();
                        }
                    }
                    title=move || {
                        if mainspring.get() {
                            "Turn the machine ahead by one beat (up to 2 seconds ahead of the spring)"
                        } else {
                            "Each turn is one beat"
                        }
                    }
                >
                    {move || if intro.get() { "Turn the crank" } else { "Crank" }}
                </button>
                <Show when=move || has_hl.get() && !intro.get()>
                    <button on:click=engrave title="Download this tuning as an engraved plate">
                        "Engrave plate"
                    </button>
                </Show>
            </div>

            <table class="sr-only">
                <caption>{move || format!("Spheres in the {}", HALLS[g.hall.get()].name)}</caption>
                <thead>
                    <tr>
                        <th>"Sphere"</th>
                        <th>"Period"</th>
                        <th>"Next chime"</th>
                    </tr>
                </thead>
                <tbody>
                    {move || {
                        chimes
                            .get()
                            .into_iter()
                            .map(|(name, p, next)| {
                                view! {
                                    <tr>
                                        <td>{name}</td>
                                        <td>{p}</td>
                                        <td>{next}</td>
                                    </tr>
                                }
                            })
                            .collect_view()
                    }}
                </tbody>
            </table>
        </section>
    }
}
