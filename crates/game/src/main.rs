//! Brass Heavens in the browser: mounts the game into `#app` and starts the clock.

use brass_game::browser;
use brass_game::game::Store;
use brass_game::ui::app::App;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

fn main() {
    let store = Store::new();
    // A panic is reported like any other error; the console still gets the message.
    std::panic::set_hook(Box::new(move |info| {
        console_error_panic_hook::hook(info);
        store.report_error(&info.to_string(), "", "panic");
    }));
    let root = browser::document()
        .get_element_by_id("app")
        .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
        .expect("#app");
    let handle = leptos::mount::mount_to(root, move || {
        provide_context(store);
        view! { <App /> }
    });
    handle.forget();
    store.start();
    if !store.sandbox && !cfg!(debug_assertions) {
        let win: web_sys::EventTarget = browser::window().into();
        browser::listen::<web_sys::Event>(&win, "load", |_| {
            let _ = browser::window()
                .navigator()
                .service_worker()
                .register("/sw.js");
        });
    }
}
