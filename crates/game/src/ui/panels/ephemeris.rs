//! Port of src/app/components/Ephemeris.svelte.

use crate::browser;
use crate::format::fmt_time;
use crate::game::Store;
use crate::render::ephemeris::EphemerisRenderer;
use brass_engine::actions::draft_changed;
use brass_engine::comets::upcoming_comets;
use brass_engine::decimal::js_number_to_string as js;
use brass_engine::derived::{comets_on, tempo};
use brass_engine::live::{compile_hall, live};
use leptos::prelude::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[component]
pub fn Ephemeris() -> impl IntoView {
    let g = expect_context::<Store>();
    let canvas = NodeRef::<leptos::html::Canvas>::new();
    let fog = Memo::new(move |_| g.read(|s| s.vigil.as_deref() == Some("fog")));
    let line = Memo::new(move |_| {
        let hall = g.hall.get();
        g.read(|s| {
            let lv = live(s);
            let hl = lv.halls.iter().find(|h| h.hall == hall);
            let t = tempo(s);
            let Some(hl) = hl.filter(|hl| hl.c.n >= 2 && hl.c.full_l != f64::INFINITY) else {
                return String::new();
            };
            if t.is_nan() || t <= 0.0 {
                return String::new();
            }
            let comet = if comets_on(s) {
                upcoming_comets(s, 1).first().map(|c| {
                    format!(
                        " Comet in {}.",
                        if c.start <= s.clock {
                            "now".to_string()
                        } else {
                            fmt_time(c.start - s.clock)
                        }
                    )
                })
            } else {
                None
            };
            let l = hl.c.full_l;
            format!(
                "Grand Conjunction every {} beats. Next in {}.{}",
                js(l),
                fmt_time((l - (s.beat % l)) / t),
                comet.unwrap_or_default()
            )
        })
    });

    let alive = Arc::new(AtomicBool::new(true));
    {
        let alive = alive.clone();
        canvas.on_load(move |cv| {
            let Some(r) = EphemerisRenderer::new(cv) else {
                return;
            };
            let mut draft_l: Option<f64> = None;
            let mut ghost_label = "";
            let mut last_draft = 0.0;
            browser::every_frame(move |now| {
                if !alive.load(Ordering::Relaxed) || crate::game::crashed() {
                    return false;
                }
                let hall = g.hall.get_untracked();
                g.peek(|s| {
                    if now - last_draft > 250.0 {
                        last_draft = now;
                        let changed = draft_changed(s);
                        draft_l = if changed || comets_on(s) {
                            compile_hall(s, hall, true).map(|d| d.c.full_l)
                        } else {
                            None
                        };
                        ghost_label = if changed {
                            "draft, if engaged now"
                        } else {
                            "if restarted now"
                        };
                        if draft_l == Some(f64::INFINITY) {
                            draft_l = None;
                        }
                    }
                    if s.vigil.as_deref() != Some("fog") {
                        r.draw(s, hall, draft_l, ghost_label);
                    }
                });
                true
            });
        });
    }
    on_cleanup(move || alive.store(false, Ordering::Relaxed));

    view! {
        <section class="eph" aria-label="Ephemeris: upcoming chimes">
            <canvas node_ref=canvas aria-hidden="true" class:hidden=move || fog.get()></canvas>
            <p class="line small">{move || line.get()}</p>
            <Show when=move || fog.get()>
                <p class="fog dim">"Fog: the Ephemeris is dark tonight. Tune by ear and eye."</p>
            </Show>
        </section>
    }
}
