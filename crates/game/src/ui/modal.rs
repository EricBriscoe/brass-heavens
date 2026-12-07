//! A modal `<dialog>` (Modal.svelte): opens with `showModal`, titled by its heading; when not
//! dismissable, Escape and outside clicks do nothing.

use leptos::html::Dialog;
use leptos::prelude::*;

#[component]
pub fn Modal(
    #[prop(into)] open: Signal<bool>,
    on_close: Callback<()>,
    #[prop(into)] title: Signal<String>,
    #[prop(optional)] paper: bool,
    #[prop(default = true)] dismissable: bool,
    children: Children,
) -> impl IntoView {
    let dlg = NodeRef::<Dialog>::new();
    let id = super::uid("dlg");
    let label = id.clone();
    Effect::new(move |_| {
        let want = open.get();
        if let Some(d) = dlg.get() {
            if want && !d.open() {
                let _ = d.show_modal();
            } else if !want && d.open() {
                d.close();
            }
        }
    });
    view! {
        <dialog
            node_ref=dlg
            class:paper=paper
            aria-labelledby=label
            closedby=if dismissable { "any" } else { "none" }
            on:cancel=move |e: leptos::ev::Event| { if !dismissable { e.prevent_default(); } }
            on:close=move |_| {
                if !dismissable && open.get_untracked() {
                    if let Some(d) = dlg.get_untracked() { let _ = d.show_modal(); }
                } else {
                    on_close.run(());
                }
            }
        >
            <h1 id=id>{move || title.get()}</h1>
            {children()}
        </dialog>
    }
}
