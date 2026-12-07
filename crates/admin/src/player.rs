//! One player's page. (Being ported: header, charts, snapshots, log, replay.)

use leptos::prelude::*;

#[component]
pub fn PlayerPage(
    id: String,
    on_back: Callback<()>,
    #[allow(unused_variables)] on_deleted: Callback<()>,
) -> impl IntoView {
    view! {
        <p><button class="link" on:click=move |_| on_back.run(())>"← All players"</button></p>
        <p class="dim">{format!("Player {id}")}</p>
    }
}
