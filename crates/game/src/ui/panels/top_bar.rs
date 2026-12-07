//! Port of src/app/components/TopBar.svelte.

use leptos::prelude::*;

#[component]
pub fn TopBar(on_dawn: Callback<()>, on_settings: Callback<()>) -> impl IntoView {
    let _ = (on_dawn, on_settings);
    view! { <div class="todo-top_bar"></div> }
}
