//! Port of src/app/components/Settings.svelte.

use leptos::prelude::*;

#[component]
pub fn Settings(#[prop(into)] open: Signal<bool>, on_close: Callback<()>) -> impl IntoView {
    let _ = (open, on_close);
    view! { <div class="todo-settings"></div> }
}
