//! Port of src/app/components/Ending.svelte.

use crate::ui::modal::Modal;
use brass_engine::content::journal::page_by_id;
use leptos::prelude::*;

#[component]
pub fn Ending(#[prop(into)] open: Signal<bool>, on_close: Callback<()>) -> impl IntoView {
    let last = page_by_id("last").expect("the last journal page");
    view! {
        <Modal open=open on_close=on_close title="The Great Chord" paper=true>
            <div class="ending-body">
                <p class="text">{last.text}</p>
                <p class="small">
                    "All seventy-nine resonances sounded at once, across four Halls. The dome is open and the sky is full."
                </p>
                <p class="small">
                    "Thank you for staying to listen. The orrery runs on; your statistics and an engraved plate of the final tuning are waiting."
                </p>
                <p class="tiny credits">
                    "Brass Heavens. Design, code and words made for this game. Typefaces: IM Fell English (Igino Marini), Alegreya Sans (Huerta Tipográfica)."
                </p>
                <form method="dialog" class="actions">
                    <button class="ink" autofocus>"Keep listening"</button>
                </form>
            </div>
        </Modal>
    }
}
