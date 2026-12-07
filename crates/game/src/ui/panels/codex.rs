//! Port of src/app/components/Codex.svelte.

use crate::format::fmt;
use crate::game::Store;
use crate::render::rosette::ratio_path;
use brass_engine::decimal::{js_number_to_string, js_round};
use brass_engine::derived::{limit, strength};
use brass_engine::jsmath;
use brass_engine::resonance::{ResDef, insight_for_level, level_from_insight, resonances_at_limit};
use leptos::prelude::*;

/// What a discovered resonance's card shows.
#[derive(Clone, Debug, PartialEq)]
struct Card {
    title: String,
    level: String,
    bar_label: String,
    width: String,
}

#[component]
pub fn Codex() -> impl IntoView {
    let g = expect_context::<Store>();
    let lim = Memo::new(move |_| g.read(limit));
    let list = Memo::new(move |_| resonances_at_limit(lim.get()));
    let found = move || {
        g.read(|s| {
            list.with(|l| {
                l.iter()
                    .filter(|r| s.codex.get(&r.key).is_some_and(|x| x.discovered))
                    .count()
            })
        })
    };

    let item = move |r: &'static ResDef| {
        let key = r.key.as_str();
        let discovered =
            Memo::new(move |_| g.read(|s| s.codex.get(key).is_some_and(|x| x.discovered)));
        let card = Memo::new(move |_| {
            g.read(|s| {
                let insight = s.codex.get(key).map_or(0.0, |x| x.insight);
                let lv = level_from_insight(insight);
                let lo = insight_for_level(lv);
                let hi = insight_for_level(lv + 1.0);
                let pct = js_number_to_string(js_round(strength(s, key, Some(0)) * 100.0));
                let lv = js_number_to_string(lv);
                Card {
                    title: format!("{}: level {lv}, strength +{pct}%", r.name),
                    level: format!("level {lv}, +{pct}%"),
                    bar_label: format!(
                        "Insight {} of {} to the next level",
                        fmt(insight - lo),
                        fmt(hi - lo)
                    ),
                    width: format!(
                        "{}%",
                        js_number_to_string(jsmath::min(
                            100.0,
                            ((insight - lo) / (hi - lo)) * 100.0
                        ))
                    ),
                }
            })
        });
        view! {
            <Show
                when=move || discovered.get()
                fallback=|| view! {
                    <li class="unknown" aria-label="Undiscovered resonance"><span class="q">"?"</span></li>
                }
            >
                <li title=move || card.with(|c| c.title.clone())>
                    <svg viewBox="0 0 48 48" aria-hidden="true"><path d=ratio_path(r.a, r.b, 48.0) /></svg>
                    <div class="ratio num">{key}</div>
                    <div class="nm">{r.name.as_str()}</div>
                    <div class="tiny dim">{move || card.with(|c| c.level.clone())}</div>
                    <div class="bar" aria-label=move || card.with(|c| c.bar_label.clone())>
                        <span style:width=move || card.with(|c| c.width.clone())></span>
                    </div>
                </li>
            </Show>
        }
    };

    view! {
        <div class="panel codex-panel">
            <p class="small dim">
                {move || format!("Every ratio two spheres can share, up to Limit {}. A resonance grows stronger the longer it sounds. Discovered ", js_number_to_string(lim.get()))}
                <span class="num">{found}</span>
                " of "
                <span class="num">{move || list.with(Vec::len)}</span>
                "."
            </p>
            <ul class="grid">
                <For each=move || list.get() key=|r| r.key.as_str() children=item />
            </ul>
        </div>
    }
}
