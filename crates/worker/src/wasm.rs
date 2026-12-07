//! The Workers runtime behind [`Host`]. JavaScript values pass through untouched: D1 rows are never
//! decoded into Rust, so `JSON.stringify` prints them exactly as the TypeScript Worker did, and
//! errors are the JavaScript errors themselves.

use std::future::Future;

use worker::Env;
use worker::js_sys::{self, Array, Object, Reflect};
use worker::wasm_bindgen::prelude::wasm_bindgen;
use worker::wasm_bindgen::{JsCast, JsValue};
use worker::wasm_bindgen_futures::JsFuture;
use worker::web_sys::{self, Request, Response};
use worker::worker_sys::{D1Database, D1PreparedStatement, Fetcher, RateLimiter};

use crate::api::{self, Body, Host, Limiter, Outcome, Param, Stmt};
use crate::js::JsStr;

#[wasm_bindgen(wasm_bindgen = ::worker::wasm_bindgen)]
extern "C" {
    /// The global `Number(v)`.
    #[wasm_bindgen(js_name = Number)]
    fn number(v: &JsValue) -> f64;
}

/// `env[name]`.
fn binding(env: &Env, name: &str) -> JsValue {
    Reflect::get(env, &JsValue::from_str(name)).unwrap_or(JsValue::UNDEFINED)
}

/// A JavaScript string with exactly these UTF-16 code units, lone surrogates included.
fn js_string(s: &JsStr) -> JsValue {
    if let Some(utf8) = s.to_utf8() {
        return JsValue::from_str(&utf8);
    }
    let mut out = js_sys::JsString::from("");
    for chunk in s.0.chunks(4096) {
        out = out.concat(&js_sys::JsString::from_char_code(chunk).into());
    }
    out.into()
}

fn param(p: &Param) -> JsValue {
    match p {
        Param::Null => JsValue::NULL,
        Param::Num(x) => JsValue::from_f64(*x),
        Param::Str(s) => js_string(s),
    }
}

struct Runtime<'a> {
    req: &'a Request,
    env: &'a Env,
}

impl Runtime<'_> {
    fn db(&self) -> D1Database {
        binding(self.env, "DB").unchecked_into()
    }
}

impl Host for Runtime<'_> {
    type Error = JsValue;
    type Value = JsValue;
    type Prepared = D1PreparedStatement;
    type Text = JsValue;

    fn method(&self) -> String {
        self.req.method()
    }

    fn header(&self, name: &str) -> Result<Option<String>, JsValue> {
        self.req.headers().get(name)
    }

    async fn text(&self) -> Result<String, JsValue> {
        Ok(JsFuture::from(self.req.text()?)
            .await?
            .as_string()
            .unwrap_or_default())
    }

    fn limit(&self, limiter: Limiter, key: &str) -> impl Future<Output = Result<bool, JsValue>> {
        // The binding is called now, so two limits can be in flight at once (`Promise.all`).
        let started = (|| {
            let options = Object::new();
            Reflect::set(&options, &"key".into(), &key.into())?;
            let limiter: RateLimiter = binding(self.env, limiter.binding()).unchecked_into();
            Ok::<_, JsValue>(JsFuture::from(limiter.limit(options)?))
        })();
        async move {
            let outcome = started?.await?;
            Ok(Reflect::get(&outcome, &"success".into())?.is_truthy())
        }
    }

    fn admin_token(&self) -> Option<String> {
        let token = binding(self.env, "ADMIN_TOKEN");
        if !token.is_truthy() {
            return None;
        }
        // A secret is a string; anything else is encoded the way TextEncoder would see it.
        token
            .as_string()
            .or_else(|| token.unchecked_into::<Object>().to_string().as_string())
    }

    fn now(&self) -> f64 {
        js_sys::Date::now()
    }

    fn prepare(&self, stmt: &Stmt) -> Result<D1PreparedStatement, JsValue> {
        let prepared = self.db().prepare(stmt.sql)?;
        if stmt.params.is_empty() {
            return Ok(prepared);
        }
        prepared.bind(stmt.params.iter().map(param).collect())
    }

    async fn batch(&self, stmts: &[D1PreparedStatement]) -> Result<Vec<JsValue>, JsValue> {
        let results: Array = JsFuture::from(self.db().batch(stmts.iter().collect())?)
            .await?
            .unchecked_into();
        results
            .iter()
            .map(|r| Reflect::get(&r, &"results".into()))
            .collect()
    }

    async fn first(&self, stmt: &D1PreparedStatement) -> Result<JsValue, JsValue> {
        JsFuture::from(stmt.first(None)?).await
    }

    fn len(&self, rows: &JsValue) -> usize {
        rows.unchecked_ref::<Array>().length() as usize
    }

    fn at(&self, rows: &JsValue, i: usize) -> JsValue {
        rows.unchecked_ref::<Array>().get(i as u32)
    }

    fn truthy(&self, v: &JsValue) -> bool {
        v.is_truthy()
    }

    fn nullish(&self, v: &JsValue) -> bool {
        v.is_null_or_undefined()
    }

    fn get(&self, row: &JsValue, key: &str) -> JsValue {
        Reflect::get(row, &key.into()).unwrap_or(JsValue::UNDEFINED)
    }

    fn number(&self, v: &JsValue) -> f64 {
        number(v)
    }

    fn sum_exceeds(&self, v: &JsValue, n: f64, limit: f64) -> bool {
        (v + &JsValue::from_f64(n)).gt(&JsValue::from_f64(limit))
    }

    fn object(&self, fields: Vec<(&'static str, JsValue)>) -> JsValue {
        let o = Object::new();
        for (k, v) in fields {
            let _ = Reflect::set(&o, &k.into(), &v);
        }
        o.into()
    }

    fn stringify(&self, v: &JsValue) -> Result<JsValue, JsValue> {
        js_sys::JSON::stringify(v).map(JsValue::from)
    }

    fn throw(&self, name: &str, message: &str) -> JsValue {
        match name {
            "TypeError" => js_sys::TypeError::new(message).into(),
            "RangeError" => js_sys::RangeError::new(message).into(),
            _ => js_sys::Error::new(message).into(),
        }
    }

    fn json_parse_error(&self, src: &str) -> JsValue {
        // The error JSON.parse itself throws, message and all.
        js_sys::JSON::parse(src)
            .err()
            .unwrap_or_else(|| js_sys::SyntaxError::new("Unexpected token").into())
    }

    fn log_error(&self, pathname: &str, e: &JsValue) {
        web_sys::console::error_3(&"api error".into(), &pathname.into(), e);
    }
}

/// `new URL(req.url).pathname`.
fn pathname(req: &Request) -> Result<String, JsValue> {
    let class: js_sys::Function = Reflect::get(&js_sys::global(), &"URL".into())?.unchecked_into();
    let url = Reflect::construct(&class, &Array::of1(&req.url().into()))?;
    Ok(Reflect::get(&url, &"pathname".into())?
        .as_string()
        .unwrap_or_default())
}

/// `json(body, status)`: `new Response(text, { status, headers })`.
fn respond(status: u16, body: &JsValue) -> Result<Response, JsValue> {
    let headers = Object::new();
    Reflect::set(&headers, &"content-type".into(), &"application/json".into())?;
    Reflect::set(&headers, &"cache-control".into(), &"no-store".into())?;
    let init = Object::new();
    Reflect::set(&init, &"status".into(), &status.into())?;
    Reflect::set(&init, &"headers".into(), &headers)?;
    let class: js_sys::Function =
        Reflect::get(&js_sys::global(), &"Response".into())?.unchecked_into();
    Ok(Reflect::construct(&class, &Array::of2(body, &init))?.unchecked_into())
}

/// The Worker's `fetch` handler. Exported by hand rather than with `#[event(fetch)]`, which answers
/// an error with a plain-text 500: as in the TypeScript, a failing asset fetch rejects, and every
/// `/api/*` failure is already a JSON 500.
#[wasm_bindgen(wasm_bindgen = ::worker::wasm_bindgen, wasm_bindgen_futures = ::worker::wasm_bindgen_futures, js_sys = ::worker::js_sys)]
pub async fn fetch(req: Request, env: Env) -> Result<Response, JsValue> {
    let host = Runtime {
        req: &req,
        env: &env,
    };
    match api::handle(&host, &pathname(&req)?).await {
        Outcome::Assets => {
            let assets: Fetcher = binding(&env, "ASSETS").unchecked_into();
            Ok(JsFuture::from(assets.fetch(&req)?).await?.unchecked_into())
        }
        Outcome::Json {
            status,
            body: Body::Text(text),
        } => respond(status, &text.into()),
        Outcome::Json {
            status,
            body: Body::Json(printed),
        } => respond(status, &printed),
    }
}
