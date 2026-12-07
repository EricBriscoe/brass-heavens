//! One series over play time: 2px brass line, hairline grid, crosshair + tooltip, arrow-key
//! reading, and a table view (LineChart.svelte).

use crate::chart::{Chart, H, Mark, PAD_B, PAD_L, PAD_R, PAD_T, Pt};
use leptos::html::Figure;
use leptos::prelude::*;

#[component]
pub fn LineChart(
    title: String,
    points: Vec<Pt>,
    #[prop(optional)] marks: Vec<Mark>,
    fmt_y: fn(f64) -> String,
    fmt_x: fn(f64) -> String,
) -> impl IntoView {
    let fig = NodeRef::<Figure>::new();
    let width = RwSignal::new(600.0);
    let measure = move || {
        if let Some(el) = fig.get_untracked() {
            let w = el.client_width() as f64;
            if w > 0.0 {
                width.set(w);
            }
        }
    };
    Effect::new(move |_| {
        if fig.get().is_some() {
            measure();
        }
    });
    let _resize = window_event_listener(leptos::ev::resize, move |_| measure());
    let chart = Memo::new({
        let (points, marks) = (points.clone(), marks.clone());
        move |_| Chart::new(points.clone(), marks.clone(), width.get())
    });
    let hover = RwSignal::new(None::<usize>);
    let table = RwSignal::new(false);
    let n = points.len();
    let title2 = title.clone();

    let on_move = move |e: leptos::ev::PointerEvent| {
        if n == 0 {
            return;
        }
        let Some(t) = e
            .current_target()
            .and_then(|t| wasm_bindgen::JsCast::dyn_into::<web_sys::Element>(t).ok())
        else {
            return;
        };
        let left = t.get_bounding_client_rect().left();
        hover.set(Some(
            chart.with_untracked(|c| c.nearest(e.client_x() as f64 - left)),
        ));
    };
    let on_key = move |e: leptos::ev::KeyboardEvent| {
        if n == 0 {
            return;
        }
        match e.key().as_str() {
            "ArrowRight" => hover.set(Some(
                hover.get_untracked().map_or(0, |h| (h + 1).min(n - 1)),
            )),
            "ArrowLeft" => hover.set(Some(
                hover.get_untracked().map_or(n - 1, |h| h.saturating_sub(1)),
            )),
            _ => return,
        }
        e.prevent_default();
    };

    view! {
        <figure class="chart" node_ref=fig>
            <figcaption class="spread">
                <span>{title.clone()}</span>
                <button class="link" on:click=move |_| table.update(|t| *t = !*t)>{move || if table.get() { "Show chart" } else { "Show table" }}</button>
            </figcaption>
            {move || {
                let c = chart.get();
                if table.get() {
                    let t = title2.clone();
                    view! {
                        <div class="scroll"><table>
                            <thead><tr><th scope="col">"Play time"</th><th scope="col">{t}</th></tr></thead>
                            <tbody>{c.rows().into_iter().map(|p| view! { <tr><td>{fmt_x(p.x)}</td><td class="num">{fmt_y(p.y)}</td></tr> }).collect_view()}</tbody>
                        </table></div>
                    }.into_any()
                } else if c.points.is_empty() {
                    view! { <p class="dim">"No measurements yet."</p> }.into_any()
                } else {
                    let first = c.points[0];
                    let last = *c.points.last().unwrap();
                    let label = format!("{}: from {} to {} over {} of play. Use the arrow keys to read values.", title2, fmt_y(first.y), fmt_y(last.y), fmt_x(last.x));
                    let w = c.width;
                    let hp = hover.get().and_then(|i| c.points.get(i).copied());
                    let near: Vec<String> = hp.map(|p| c.near(p.x).into_iter().map(|m| m.label.clone()).collect()).unwrap_or_default();
                    view! {
                        <svg width=w height=H role="img" aria-label=label tabindex="0"
                            on:pointermove=on_move on:pointerleave=move |_| hover.set(None) on:keydown=on_key on:blur=move |_| hover.set(None)>
                            {c.y_ticks().into_iter().map(|y| view! {
                                <line class="grid" x1=PAD_L x2=w - PAD_R y1=c.sy(y) y2=c.sy(y) />
                                <text class="tick" x=PAD_L - 6.0 y=c.sy(y) + 4.0 text-anchor="end">{fmt_y(y)}</text>
                            }).collect_view()}
                            {c.x_ticks().into_iter().map(|x| view! { <text class="tick" x=c.sx(x) y=H - 6.0 text-anchor="middle">{fmt_x(x)}</text> }).collect_view()}
                            {c.labelled().into_iter().map(|m| view! {
                                <line class="mark" x1=m.px x2=m.px y1=PAD_T - 4.0 y2=H - PAD_B />
                                {m.show.then(|| view! { <text class="mlabel" x=m.px + 3.0 y=PAD_T - 8.0>{m.label.clone()}</text> })}
                            }).collect_view()}
                            <path d=c.path() class="line" />
                            <circle class="dot" cx=c.sx(last.x) cy=c.sy(last.y) r="4" />
                            <text class="end" x=c.sx(last.x) + 8.0 y=c.sy(last.y) + 4.0>{fmt_y(last.y)}</text>
                            {hp.map(|p| view! {
                                <line class="cross" x1=c.sx(p.x) x2=c.sx(p.x) y1=PAD_T y2=H - PAD_B />
                                <circle class="dot" cx=c.sx(p.x) cy=c.sy(p.y) r="4" />
                            })}
                        </svg>
                        {hp.map(|p| view! {
                            <div class="tip" style:left=format!("{}px", (w - 190.0).min(c.sx(p.x) + 10.0)) role="status">
                                <div class="dim">{format!("{} of play", fmt_x(p.x))}</div>
                                <div><span class="key"></span>{fmt_y(p.y)}</div>
                                {near.into_iter().map(|l| view! { <div class="dim">{l}</div> }).collect_view()}
                            </div>
                        })}
                    }.into_any()
                }
            }}
        </figure>
    }
}
