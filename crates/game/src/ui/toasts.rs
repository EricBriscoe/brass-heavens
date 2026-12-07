//! The notifications region (Toasts.svelte). Focus inside it holds every toast; dismissing one
//! moves focus to the next, or back where it came from.

use crate::store::Toasts;
use leptos::html::Div;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

#[component]
pub fn ToastList(
    toasts: RwSignal<Toasts>,
    #[prop(into, optional)] hidden: Signal<bool>,
) -> impl IntoView {
    let region = NodeRef::<Div>::new();
    let return_to = StoredValue::new_local(None::<web_sys::HtmlElement>);
    Effect::new(move |_| {
        let h = hidden.get();
        toasts.update(|t| t.suppressed = h);
    });
    let inside = move |n: Option<web_sys::EventTarget>| {
        let (Some(r), Some(n)) = (
            region.get_untracked(),
            n.and_then(|t| t.dyn_into::<web_sys::Node>().ok()),
        ) else {
            return false;
        };
        r.contains(Some(&n))
    };
    let dismiss = move |id: u64| {
        let i = toasts.with_untracked(|t| t.list.iter().position(|x| x.id == id).unwrap_or(0));
        toasts.update(|t| t.dismiss(id));
        request_animation_frame(move || {
            let Some(r) = region.get_untracked() else {
                return;
            };
            let buttons = r.query_selector_all("button").ok();
            let n = buttons.as_ref().map_or(0, |b| b.length());
            let next = (n > 0)
                .then(|| {
                    buttons
                        .as_ref()
                        .and_then(|b| b.item(i.min(n as usize - 1) as u32))
                })
                .flatten();
            if let Some(b) = next.and_then(|b| b.dyn_into::<web_sys::HtmlElement>().ok()) {
                let _ = b.focus();
            } else {
                toasts.update(|t| t.held = false);
                let target = return_to
                    .get_value()
                    .or_else(|| web_sys::window()?.document()?.body());
                if let Some(t) = target {
                    let _ = t.focus();
                }
            }
        });
    };
    view! {
        <div class="toasts" role="region" aria-label="Notifications" hidden=move || hidden.get() node_ref=region
            on:focusin=move |e: leptos::ev::FocusEvent| {
                let held = toasts.with_untracked(|t| t.held);
                let from = e.related_target();
                if !held && from.is_some() && !inside(from.clone())
                    && let Some(el) = from.and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok()) {
                    return_to.set_value(Some(el));
                }
                toasts.update(|t| t.held = true);
            }
            on:focusout=move |e: leptos::ev::FocusEvent| {
                if !inside(e.related_target()) { toasts.update(|t| t.held = false); }
            }>
            <For each=move || toasts.with(|t| t.list.clone()) key=|t| t.id let:t>
                <div class=format!("toast {}", t.kind.class())>
                    // A journal burst rewrites its toast's text in place: read it live.
                    <span>{move || toasts.with(|ts| ts.list.iter().find(|x| x.id == t.id).map(|x| x.text.clone())).unwrap_or_else(|| t.text.clone())}</span>
                    <button aria-label="Dismiss notification" on:click=move |_| dismiss(t.id)>"×"</button>
                </div>
            </For>
        </div>
    }
}
