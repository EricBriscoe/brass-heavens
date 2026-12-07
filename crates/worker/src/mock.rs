//! An in-memory [`Host`] for tests: answers from canned data and records every call it gets.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::future::Future;
use std::task::{Context, Poll, Waker};

use crate::api::{Host, Limiter, Stmt};
use crate::js::{self, Arr, JsStr, Json, Obj};

/// How a rate limiter answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Limit {
    #[default]
    Pass,
    Block,
    Throw,
}

/// Something the handler asked of the runtime.
#[derive(Debug, Clone, PartialEq)]
pub enum Call {
    Limit(Limiter, String),
    Batch(Vec<Stmt>),
    First(Stmt),
    /// `console.error('api error', pathname, e)`.
    Logged(String),
}

#[derive(Default)]
pub struct Mock {
    pub method: String,
    pub headers: Vec<(String, String)>,
    /// What `req.text()` resolves to, or the error it rejects with.
    pub body: Option<Result<String, String>>,
    pub token: Option<String>,
    pub now: f64,
    pub ingest_limit: Limit,
    pub ip_limit: Limit,
    pub admin_limit: Limit,
    /// The `results` of each statement D1 runs, in order; an empty array once these run out.
    pub results: RefCell<VecDeque<Json>>,
    /// What `first()` resolves to (`null` when unset).
    pub first: RefCell<Option<Json>>,
    pub db_throws: bool,
    pub calls: RefCell<Vec<Call>>,
}

impl Mock {
    pub fn new(method: &str) -> Mock {
        Mock {
            method: method.into(),
            now: 1.8e12,
            ..Mock::default()
        }
    }

    pub fn header(mut self, name: &str, value: &str) -> Mock {
        self.headers.push((name.into(), value.into()));
        self
    }

    pub fn body(mut self, body: &str) -> Mock {
        self.body = Some(Ok(body.into()));
        self
    }

    pub fn calls(&self) -> Vec<Call> {
        self.calls.borrow().clone()
    }

    fn call(&self, c: Call) {
        self.calls.borrow_mut().push(c);
    }
}

impl Host for Mock {
    type Error = String;
    type Value = Json;
    type Prepared = Stmt;
    type Text = String;

    fn method(&self) -> String {
        self.method.clone()
    }

    fn header(&self, name: &str) -> Result<Option<String>, String> {
        Ok(self
            .headers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.clone()))
    }

    async fn text(&self) -> Result<String, String> {
        self.body.clone().unwrap_or(Ok(String::new()))
    }

    fn limit(&self, limiter: Limiter, key: &str) -> impl Future<Output = Result<bool, String>> {
        // Asked now, answered when awaited: like a binding call that returns a promise.
        self.call(Call::Limit(limiter, key.into()));
        let answer = match limiter {
            Limiter::Ingest => self.ingest_limit,
            Limiter::IngestIp => self.ip_limit,
            Limiter::Admin => self.admin_limit,
        };
        std::future::ready(match answer {
            Limit::Pass => Ok(true),
            Limit::Block => Ok(false),
            Limit::Throw => Err("Error: limiter down".into()),
        })
    }

    fn admin_token(&self) -> Option<String> {
        self.token.clone()
    }

    fn now(&self) -> f64 {
        self.now
    }

    fn prepare(&self, stmt: &Stmt) -> Result<Stmt, String> {
        Ok(stmt.clone())
    }

    async fn batch(&self, stmts: &[Stmt]) -> Result<Vec<Json>, String> {
        self.call(Call::Batch(stmts.to_vec()));
        if self.db_throws {
            return Err("Error: D1_ERROR".into());
        }
        let mut results = self.results.borrow_mut();
        Ok(stmts
            .iter()
            .map(|_| results.pop_front().unwrap_or(Json::Arr(Arr::default())))
            .collect())
    }

    async fn first(&self, stmt: &Stmt) -> Result<Json, String> {
        self.call(Call::First(stmt.clone()));
        if self.db_throws {
            return Err("Error: D1_ERROR".into());
        }
        Ok(self.first.borrow_mut().take().unwrap_or(Json::Null))
    }

    fn len(&self, rows: &Json) -> usize {
        match rows {
            Json::Arr(a) => a.0.len(),
            _ => 0,
        }
    }

    fn at(&self, rows: &Json, i: usize) -> Json {
        match rows {
            Json::Arr(a) => a.0.get(i).cloned().unwrap_or(Json::Null),
            _ => Json::Null,
        }
    }

    fn truthy(&self, v: &Json) -> bool {
        match v {
            Json::Null => false,
            Json::Bool(b) => *b,
            Json::Num(x) => !(x.is_nan() || *x == 0.0),
            Json::Str(s) => !s.is_empty(),
            Json::Arr(_) | Json::Obj(_) => true,
        }
    }

    fn nullish(&self, v: &Json) -> bool {
        *v == Json::Null
    }

    /// A missing property reads as `null` here (JSON has no `undefined`).
    fn get(&self, row: &Json, key: &str) -> Json {
        match row {
            Json::Obj(o) => o.get(key).cloned().unwrap_or(Json::Null),
            _ => Json::Null,
        }
    }

    fn number(&self, v: &Json) -> f64 {
        js::to_number(Some(v)).unwrap_or(f64::NAN)
    }

    fn sum_exceeds(&self, v: &Json, n: f64, limit: f64) -> bool {
        match v {
            Json::Null => n > limit,
            Json::Bool(b) => f64::from(u8::from(*b)) + n > limit,
            Json::Num(x) => x + n > limit,
            // A string (or an object, through its string) concatenates; `>` then reads it back.
            other => {
                let mut sum = js::to_string(other).unwrap_or_default();
                sum.0.extend(js::number_to_string(n).encode_utf16());
                js::string_to_number(&sum) > limit
            }
        }
    }

    fn object(&self, fields: Vec<(&'static str, Json)>) -> Json {
        Json::Obj(Obj::new(
            fields
                .into_iter()
                .map(|(k, v)| (JsStr::new(k), v))
                .collect(),
        ))
    }

    fn stringify(&self, v: &Json) -> Result<String, String> {
        Ok(js::stringify(v))
    }

    fn throw(&self, name: &str, message: &str) -> String {
        format!("{name}: {message}")
    }

    fn json_parse_error(&self, _src: &str) -> String {
        "SyntaxError".into()
    }

    fn log_error(&self, _pathname: &str, e: &String) {
        self.call(Call::Logged(e.clone()));
    }
}

/// Runs a future that never waits (the mock answers at once).
pub fn block_on<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        Poll::Pending => panic!("a mock future waited"),
    }
}
