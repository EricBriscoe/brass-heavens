//! Runs Harmonist searches in a Web Worker (src/app/harmonistClient.ts). A worker that fails, or a
//! search that takes over 30 s, rejects every pending search and the next one starts a fresh worker.

use brass_engine::harmonist::{SearchInput, SearchResult};
use serde::{Deserialize, Serialize};

/// The worker's first message: it is listening.
pub const READY: &str = "ready";

#[derive(Serialize, Deserialize)]
pub struct Request {
    pub id: u32,
    pub input: SearchInput,
    pub budget: f64,
    pub seed: f64,
}

#[derive(Serialize, Deserialize)]
pub struct Response {
    pub id: u32,
    pub periods: Vec<f64>,
    /// None for −∞ (no tuning found), which JSON cannot carry.
    pub score: Option<f64>,
    pub evals: f64,
    pub ms: f64,
}

impl From<Response> for SearchResult {
    fn from(r: Response) -> Self {
        SearchResult {
            periods: r.periods,
            score: r.score.unwrap_or(f64::NEG_INFINITY),
            evals: r.evals,
        }
    }
}

mod web {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;
    use wasm_bindgen::JsCast;
    use wasm_bindgen::prelude::*;

    const TIMEOUT_MS: i32 = 30_000;
    /// Loads the worker binary (`crates/game/harmonist-worker-loader.js`).
    const WORKER_URL: &str = "/harmonist-worker-loader.js";

    struct Pending {
        resolve: js_sys::Function,
        reject: js_sys::Function,
        timer: i32,
    }

    thread_local! {
        static WORKER: RefCell<Option<web_sys::Worker>> = const { RefCell::new(None) };
        /// Requests waiting for the worker to say it is ready.
        static OUTBOX: RefCell<Option<Vec<String>>> = const { RefCell::new(Some(Vec::new())) };
        static PENDING: RefCell<HashMap<u32, Pending>> = RefCell::new(HashMap::new());
        static NEXT: Cell<u32> = const { Cell::new(1) };
    }

    fn fail_all(msg: &str) {
        let all: Vec<Pending> = PENDING.with(|p| p.borrow_mut().drain().map(|(_, v)| v).collect());
        for p in all {
            crate::browser::window().clear_timeout_with_handle(p.timer);
            let _ = p.reject.call1(&JsValue::NULL, &JsValue::from_str(msg));
        }
        if let Some(w) = WORKER.with(|w| w.borrow_mut().take()) {
            w.terminate(); // the next request starts a fresh worker
        }
        OUTBOX.with(|o| *o.borrow_mut() = Some(Vec::new()));
    }

    fn send(w: &web_sys::Worker, text: String) {
        let held = OUTBOX.with(|o| match o.borrow_mut().as_mut() {
            Some(q) => {
                q.push(text.clone());
                true
            }
            None => false,
        });
        if !held && let Err(e) = w.post_message(&JsValue::from_str(&text)) {
            fail_all(&crate::browser::error_message(&e));
        }
    }

    fn worker() -> Result<web_sys::Worker, String> {
        if let Some(w) = WORKER.with(|w| w.borrow().clone()) {
            return Ok(w);
        }
        let w = web_sys::Worker::new(WORKER_URL).map_err(|e| crate::browser::error_message(&e))?;
        let onmessage =
            Closure::<dyn FnMut(web_sys::MessageEvent)>::new(|e: web_sys::MessageEvent| {
                let Some(text) = e.data().as_string() else {
                    return fail_all("The Harmonist sent an unreadable answer.");
                };
                if text == READY {
                    // Send what was held while the worker's module loaded.
                    let queued = OUTBOX.with(|o| o.borrow_mut().take()).unwrap_or_default();
                    if let Some(w) = WORKER.with(|w| w.borrow().clone()) {
                        for q in queued {
                            send(&w, q);
                        }
                    }
                    return;
                }
                let Ok(res) = serde_json::from_str::<Response>(&text) else {
                    return fail_all("The Harmonist sent an unreadable answer.");
                };
                let Some(p) = PENDING.with(|p| p.borrow_mut().remove(&res.id)) else {
                    return;
                };
                crate::browser::window().clear_timeout_with_handle(p.timer);
                let _ = p.resolve.call1(&JsValue::NULL, &JsValue::from_str(&text));
            });
        w.set_onmessage(Some(onmessage.as_ref().unchecked_ref()));
        onmessage.forget();
        let onerror = Closure::<dyn FnMut(web_sys::Event)>::new(|_| {
            fail_all("The Harmonist could not start. Reload the page to fetch the latest version.")
        });
        w.set_onerror(Some(onerror.as_ref().unchecked_ref()));
        onerror.forget();
        let onmessageerror = Closure::<dyn FnMut(web_sys::Event)>::new(|_| {
            fail_all("The Harmonist sent an unreadable answer.")
        });
        w.set_onmessageerror(Some(onmessageerror.as_ref().unchecked_ref()));
        onmessageerror.forget();
        WORKER.with(|slot| *slot.borrow_mut() = Some(w.clone()));
        Ok(w)
    }

    /// Run a tuning search off the main thread. Errs if the worker fails or takes over 30 s.
    pub async fn search(
        input: SearchInput,
        budget: f64,
        seed: f64,
    ) -> Result<SearchResult, String> {
        let id = NEXT.with(|n| n.replace(n.get() + 1));
        let req = serde_json::to_string(&Request {
            id,
            input,
            budget,
            seed,
        })
        .map_err(|e| e.to_string())?;
        let w = worker()?;
        let promise = js_sys::Promise::new(&mut |resolve, reject| {
            let timeout =
                Closure::once_into_js(|| fail_all("The Harmonist took too long and was stopped."));
            let timer = crate::browser::window()
                .set_timeout_with_callback_and_timeout_and_arguments_0(
                    timeout.unchecked_ref(),
                    TIMEOUT_MS,
                )
                .unwrap_or(0);
            PENDING.with(|p| {
                p.borrow_mut().insert(
                    id,
                    Pending {
                        resolve,
                        reject,
                        timer,
                    },
                )
            });
        });
        send(&w, req);
        let text = wasm_bindgen_futures::JsFuture::from(promise)
            .await
            .map_err(|e| crate::browser::error_message(&e))?;
        let res: Response = serde_json::from_str(&text.as_string().unwrap_or_default())
            .map_err(|e| e.to_string())?;
        Ok(res.into())
    }
}

pub use web::search;
