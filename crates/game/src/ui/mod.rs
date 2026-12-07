//! The game's Leptos UI: the app shell, its panels, dialogs, toasts and screen-reader announcements.

pub mod app;
pub mod modal;
pub mod panels;
pub mod toasts;

use leptos::prelude::*;
use std::rc::Rc;

/// A question waiting in the "Are you sure?" dialog.
#[derive(Clone)]
pub struct ConfirmReq {
    pub text: String,
    pub ok: String,
    pub run: Rc<dyn Fn()>,
}

/// Context: ask the player to confirm something (see [`Confirm::ask`] in `app.rs`).
#[derive(Clone, Copy)]
pub struct Confirm(pub RwSignal<Option<ConfirmReq>, LocalStorage>);

/// Screen-reader announcement (`ariaNotify` where supported, else the polite `#live-region`).
pub fn announce(text: &str) {
    use wasm_bindgen::JsCast;
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    if let Ok(f) = js_sys::Reflect::get(&doc, &"ariaNotify".into())
        && let Some(f) = f.dyn_ref::<js_sys::Function>()
    {
        let _ = f.call1(&doc, &text.into());
        return;
    }
    if let Some(el) = doc.get_element_by_id("live-region") {
        el.set_text_content(Some(""));
        let text = text.to_string();
        leptos::prelude::set_timeout(
            move || el.set_text_content(Some(&text)),
            std::time::Duration::from_millis(30),
        );
    }
}

/// A fresh id for `aria-labelledby` and friends.
pub fn uid(prefix: &str) -> String {
    format!("{prefix}-{}", (js_sys::Math::random() * 1e12) as u64)
}
