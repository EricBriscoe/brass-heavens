//! The Harmonist's tuning search, run in a Web Worker so long searches never stall the game
//! (src/app/harmonist.worker.ts). Messages are JSON text: see `brass_game::harmonist_client`.

use brass_engine::harmonist::search_tuning;
use brass_engine::math::mulberry32;
use brass_game::harmonist_client::{READY, Request, Response};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

fn main() {
    console_error_panic_hook::set_once();
    let scope: web_sys::DedicatedWorkerGlobalScope = js_sys::global().unchecked_into();
    let reply = scope.clone();
    let onmessage =
        Closure::<dyn FnMut(web_sys::MessageEvent)>::new(move |e: web_sys::MessageEvent| {
            let Some(text) = e.data().as_string() else {
                return;
            };
            let Ok(req) = serde_json::from_str::<Request>(&text) else {
                return;
            };
            let perf = js_sys::Reflect::get(&js_sys::global(), &"performance".into())
                .ok()
                .and_then(|p| p.dyn_into::<web_sys::Performance>().ok());
            let t0 = perf.as_ref().map_or(0.0, |p| p.now());
            let mut rng = mulberry32(req.seed);
            let r = search_tuning(&req.input, req.budget, &mut || rng.next());
            let ms = perf.as_ref().map_or(0.0, |p| p.now()) - t0;
            let res = Response {
                id: req.id,
                periods: r.periods,
                score: r.score.is_finite().then_some(r.score),
                evals: r.evals,
                ms,
            };
            if let Ok(out) = serde_json::to_string(&res) {
                let _ = reply.post_message(&JsValue::from_str(&out));
            }
        });
    scope.set_onmessage(Some(onmessage.as_ref().unchecked_ref()));
    onmessage.forget();
    // Messages sent before the module finished loading had no listener; the client waits for this.
    let _ = scope.post_message(&JsValue::from_str(READY));
}
