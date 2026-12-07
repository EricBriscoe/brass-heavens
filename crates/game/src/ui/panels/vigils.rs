//! Port of src/app/components/Vigils.svelte (its `confirm` prop is the `Confirm` context: `expect_context::<Confirm>().ask(..)`).

use leptos::prelude::*;

#[component]
pub fn Vigils() -> impl IntoView {
    view! { <div class="todo-vigils"></div> }
}
