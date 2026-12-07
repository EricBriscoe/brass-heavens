//! Port of src/app/components/Journal.svelte.

use crate::game::Store;
use brass_engine::content::journal::JOURNAL;
use leptos::prelude::*;

#[component]
pub fn Journal() -> impl IntoView {
    let g = expect_context::<Store>();
    // Indices into JOURNAL of the pages found, in journal order.
    let pages = Memo::new(move |_| {
        g.read(|s| {
            (0..JOURNAL.len())
                .filter(|&i| s.journal.get(JOURNAL[i].id).is_some())
                .collect::<Vec<usize>>()
        })
    });
    Effect::new(move |_| {
        let n = pages.with(Vec::len) as f64;
        if n > g.peek(|s| s.journal_seen) {
            g.act(|s| s.journal_seen = n);
        }
    });
    view! {
        <div class="panel journal-panel">
            <p class="small dim">
                <span class="num">{move || pages.with(Vec::len)}</span>
                {format!(" of {} pages found.", JOURNAL.len())}
            </p>
            <ol class="pages">
                <For
                    each=move || pages.get().into_iter().rev()
                    key=|&i| JOURNAL[i].id
                    let:i
                >
                    <li>
                        <article class="page">
                            <h3>{format!("{}.", JOURNAL[i].n)}</h3>
                            <p class="text">{JOURNAL[i].text}</p>
                            <p class="hint">{JOURNAL[i].hint}</p>
                        </article>
                    </li>
                </For>
            </ol>
        </div>
    }
}
