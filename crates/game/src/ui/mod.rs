//! Leptos components that need no engine: dialogs, toasts, screen-reader announcements.

pub mod modal;
pub mod toasts;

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
