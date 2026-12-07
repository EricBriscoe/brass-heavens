//! Port of src/app/components/Workbench.svelte.

use leptos::prelude::*;

#[component]
pub fn Workbench(#[prop(optional)] in_tab: bool) -> impl IntoView {
    let _ = in_tab;
    view! { <div class="todo-workbench"></div> }
}
