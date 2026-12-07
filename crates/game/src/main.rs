//! Brass Heavens in the browser (Rust/WASM port in progress; see docs/superpowers/plans/2026-12-07-rust-port.md).

use brass_engine::decimal::Decimal;
use leptos::prelude::*;

#[component]
fn App() -> impl IntoView {
    let (lumen, set_lumen) = signal(Decimal::ZERO);
    view! {
        <main>
            <p aria-label="Lumen">{move || lumen.get().to_string()}</p>
            <button on:click=move |_| set_lumen.update(|l| *l = *l + Decimal::from(1.0))>"Turn the crank"</button>
        </main>
    }
}

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(App);
}
