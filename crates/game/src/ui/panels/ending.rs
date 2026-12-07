//! Port of src/app/components/Ending.svelte.

use leptos::prelude::*;

#[component]
pub fn Ending(#[prop(into)] open: Signal<bool>, on_close: Callback<()>) -> impl IntoView {
    let _ = (open, on_close);
    view! { <div class="todo-ending"></div> }
}
