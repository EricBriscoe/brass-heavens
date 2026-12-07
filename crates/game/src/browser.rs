//! The browser, as the game sees it: storage, clocks, ids, the device and the page.

use crate::saveguard::KeyValue;
use crate::store::SaveStore;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;

/// "<git sha>-<date>" (the TypeScript game's `__BUILD__`).
pub const BUILD: &str = env!("BRASS_BUILD");

pub fn window() -> web_sys::Window {
    web_sys::window().expect("a browser window")
}

pub fn document() -> web_sys::Document {
    window().document().expect("a document")
}

/// `localStorage`; failures (blocked, full) read as absent and writes are best effort.
#[derive(Clone, Copy, Default)]
pub struct Local;

fn ls() -> Option<web_sys::Storage> {
    window().local_storage().ok().flatten()
}

impl KeyValue for Local {
    fn get(&self, key: &str) -> Option<String> {
        ls()?.get_item(key).ok().flatten()
    }
    fn set(&self, key: &str, value: &str) {
        if let Some(s) = ls() {
            let _ = s.set_item(key, value);
        }
    }
}

impl SaveStore for Local {
    fn remove(&self, key: &str) {
        if let Some(s) = ls() {
            let _ = s.remove_item(key);
        }
    }
    fn try_set(&self, key: &str, value: &str) -> Result<(), String> {
        let s = ls().ok_or_else(|| "storage is unavailable".to_string())?;
        s.set_item(key, value).map_err(|e| error_message(&e))
    }
}

/// The message of a thrown JavaScript value.
pub fn error_message(e: &wasm_bindgen::JsValue) -> String {
    e.dyn_ref::<js_sys::Error>()
        .map(|e| String::from(e.message()))
        .or_else(|| e.as_string())
        .unwrap_or_else(|| format!("{e:?}"))
}

/// Wall-clock ms (`Date.now()`): survives sleep.
pub fn now() -> f64 {
    js_sys::Date::now()
}

/// `performance.now()`.
pub fn perf_now() -> f64 {
    window().performance().map_or_else(now, |p| p.now())
}

/// A random id of word characters and dashes.
pub fn rid() -> String {
    let c = window().crypto().ok();
    let raw = c.map(|c| c.random_uuid()).unwrap_or_else(|| {
        format!(
            "{:x}{:x}",
            (js_sys::Math::random() * 1e15) as u64,
            now() as u64
        )
    });
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect()
}

/// `?sandbox`: a copy of a playtest save opened from the admin page. Never saved, never recorded.
pub fn sandbox() -> bool {
    let search = window().location().search().unwrap_or_default();
    web_sys::UrlSearchParams::new_with_str(&search)
        .map(|q| q.has("sandbox"))
        .unwrap_or(false)
}

pub fn media(q: &str) -> bool {
    window()
        .match_media(q)
        .ok()
        .flatten()
        .is_some_and(|m| m.matches())
}

/// Browser family, touch, and screen size (sent with playtest batches).
pub fn device() -> Value {
    let w = window();
    let ua = w.navigator().user_agent().unwrap_or_default();
    let browser = if ua.contains("Edg/") {
        "Edge"
    } else if ua.contains("Firefox/") {
        "Firefox"
    } else if ua.contains("Chrome/") {
        "Chrome"
    } else if ua.contains("Safari/") {
        "Safari"
    } else {
        "Other"
    };
    let num = |v: Result<wasm_bindgen::JsValue, wasm_bindgen::JsValue>| {
        v.ok().and_then(|v| v.as_f64()).unwrap_or(0.0)
    };
    let dpr = w.device_pixel_ratio();
    json!({
        "browser": browser,
        "mobile": media("(pointer: coarse)"),
        "w": crate::playtest::jnum(num(w.inner_width())),
        "h": crate::playtest::jnum(num(w.inner_height())),
        "dpr": crate::playtest::jnum(if dpr > 0.0 { dpr } else { 1.0 }),
    })
}

/// The host of the page that linked here, if any.
pub fn referrer_host() -> String {
    let r = document().referrer();
    if r.is_empty() {
        return String::new();
    }
    web_sys::Url::new(&r).map(|u| u.host()).unwrap_or_default()
}

pub fn hidden() -> bool {
    document().hidden()
}

/// Run `f` on every animation frame until it returns false.
pub fn every_frame(mut f: impl FnMut(f64) -> bool + 'static) {
    use std::cell::RefCell;
    use std::rc::Rc;
    use wasm_bindgen::closure::Closure;
    type Slot = Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>>;
    let cb: Slot = Rc::new(RefCell::new(None));
    let again = cb.clone();
    // The next frame is asked for before the body runs, so a failure in the body (which aborts
    // it) does not stop the loop; a body that returns false cancels it.
    *cb.borrow_mut() = Some(Closure::new(move |t: f64| {
        let next = again.borrow().as_ref().and_then(|c| {
            window()
                .request_animation_frame(c.as_ref().unchecked_ref())
                .ok()
        });
        if !f(t)
            && let Some(id) = next
        {
            let _ = window().cancel_animation_frame(id);
        }
    }));
    if let Some(c) = cb.borrow().as_ref() {
        let _ = window().request_animation_frame(c.as_ref().unchecked_ref());
    }
}

/// Run `f` every `ms` milliseconds, for the life of the page.
pub fn every(ms: i32, f: impl FnMut() + 'static) {
    let c = wasm_bindgen::closure::Closure::<dyn FnMut()>::new(f);
    let _ = window()
        .set_interval_with_callback_and_timeout_and_arguments_0(c.as_ref().unchecked_ref(), ms);
    c.forget();
}

/// Listen for `event` on `target` for the life of the page.
pub fn listen<E: JsCast + 'static>(
    target: &web_sys::EventTarget,
    event: &str,
    mut f: impl FnMut(E) + 'static,
) {
    let c = wasm_bindgen::closure::Closure::<dyn FnMut(web_sys::Event)>::new(
        move |e: web_sys::Event| f(e.unchecked_into::<E>()),
    );
    let _ = target.add_event_listener_with_callback(event, c.as_ref().unchecked_ref());
    c.forget();
}

/// POST JSON; resolves to the HTTP status (0 if the request never got an answer).
pub async fn post_json(url: &str, body: &str, keepalive: bool) -> u16 {
    let init = web_sys::RequestInit::new();
    init.set_method("POST");
    init.set_body(&wasm_bindgen::JsValue::from_str(body));
    // `keepalive` is not in web-sys's stable bindings; set it on the init object directly.
    let _ = js_sys::Reflect::set(&init, &"keepalive".into(), &keepalive.into());
    let headers = web_sys::Headers::new().ok();
    if let Some(h) = &headers {
        let _ = h.set("content-type", "application/json");
        init.set_headers(h);
    }
    let Ok(req) = web_sys::Request::new_with_str_and_init(url, &init) else {
        return 0;
    };
    match wasm_bindgen_futures::JsFuture::from(window().fetch_with_request(&req)).await {
        Ok(r) => r.dyn_into::<web_sys::Response>().map_or(0, |r| r.status()),
        Err(_) => 0,
    }
}
