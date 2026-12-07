//! The Rust handler and JavaScript built-ins against the TypeScript Worker, case by case.
//! `scripts/fixtures/worker.ts` ran `worker/index.ts` with a recording mock environment; here the
//! same requests run through [`api::handle`] with the same mock data, and everything observable
//! must match: status, body, rate-limit keys, every D1 statement and each value bound to it.

use std::collections::VecDeque;

use crate::api::{self, Body, Outcome, Param, Stmt};
use crate::js::{self, JsStr, Json, Obj, Throw};
use crate::mock::{Call, Limit, Mock, block_on};

fn fixture() -> Obj {
    match js::parse(include_str!("../tests/fixtures/worker.json")) {
        Some(Json::Obj(o)) => o,
        _ => panic!("the fixture is not a JSON object"),
    }
}

fn items(v: Option<&Json>) -> &[Json] {
    match v {
        Some(Json::Arr(a)) => &a.0,
        other => panic!("expected an array, got {other:?}"),
    }
}

fn units(v: Option<&Json>) -> &JsStr {
    match v {
        Some(Json::Str(s)) => s,
        other => panic!("expected a string, got {other:?}"),
    }
}

fn text(v: Option<&Json>) -> String {
    String::from_utf16(&units(v).0).expect("well-formed")
}

fn num(v: Option<&Json>) -> f64 {
    match v {
        Some(Json::Num(x)) => *x,
        other => panic!("expected a number, got {other:?}"),
    }
}

fn quoted(s: &JsStr) -> String {
    let mut out = String::new();
    js::quote(s, &mut out);
    out
}

fn fnv(units: &[u16]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for &u in units {
        h = (h ^ u64::from(u)).wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

fn show_param(p: &Param) -> String {
    match p {
        Param::Null => "null".into(),
        Param::Num(x) if *x == 0.0 && x.is_sign_negative() => "n:-0".into(),
        Param::Num(x) => format!("n:{}", js::number_to_string(*x)),
        Param::Str(s) if s.len() > 4096 => format!("long:{}:{}", s.len(), fnv(&s.0)),
        Param::Str(s) => quoted(s),
    }
}

fn show_stmt(s: &Stmt) -> String {
    format!(
        "{:?} ({})",
        s.sql,
        s.params
            .iter()
            .map(show_param)
            .collect::<Vec<_>>()
            .join(", ")
    )
}

/// Calls as lines, one per statement, so a mismatch points at the statement.
fn show_calls(calls: &[Call]) -> Vec<String> {
    let mut out = Vec::new();
    for c in calls {
        match c {
            Call::Limit(l, key) => out.push(format!(
                "limit {} {}",
                l.binding(),
                quoted(&JsStr::new(key))
            )),
            Call::Batch(stmts) => {
                out.push("batch".into());
                out.extend(stmts.iter().map(|s| format!("  {}", show_stmt(s))));
            }
            Call::First(s) => out.push(format!("first {}", show_stmt(s))),
            Call::Logged(_) => out.push("logged".into()),
        }
    }
    out
}

fn expected_param(v: &Json) -> String {
    match v {
        Json::Null => "null".into(),
        Json::Str(s) => quoted(s),
        Json::Arr(a) => match text(a.0.first()).as_str() {
            "n" => format!("n:{}", text(a.0.get(1))),
            "long" => format!("long:{}:{}", num(a.0.get(1)), text(a.0.get(2))),
            other => panic!("unknown parameter tag {other}"),
        },
        other => panic!("unexpected parameter {other:?}"),
    }
}

fn expected_stmt(v: &Json, sqls: &[String]) -> String {
    let [sql, params] = items(Some(v)) else {
        panic!("bad statement {v:?}")
    };
    let params: Vec<String> = items(Some(params)).iter().map(expected_param).collect();
    format!(
        "{:?} ({})",
        sqls[num(Some(sql)) as usize],
        params.join(", ")
    )
}

fn expected_calls(calls: &[Json], sqls: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for c in calls {
        let c = items(Some(c));
        match text(c.first()).as_str() {
            "limit" => out.push(format!(
                "limit {} {}",
                text(c.get(1)),
                quoted(units(c.get(2)))
            )),
            "batch" => {
                out.push("batch".into());
                for s in items(c.get(1)) {
                    match s {
                        Json::Obj(run) => {
                            let line = format!(
                                "  {}",
                                expected_stmt(run.get("stmt").expect("stmt"), sqls)
                            );
                            out.extend(std::iter::repeat_n(line, num(run.get("times")) as usize));
                        }
                        s => out.push(format!("  {}", expected_stmt(s, sqls))),
                    }
                }
            }
            "first" => out.push(format!(
                "first {}",
                expected_stmt(c.get(1).expect("statement"), sqls)
            )),
            "logged" => out.push("logged".into()),
            other => panic!("unknown call {other}"),
        }
    }
    out
}

fn limit(c: &Obj, name: &str) -> Limit {
    match c.get("limits").and_then(|l| {
        if let Json::Obj(l) = l {
            l.get(name)
        } else {
            None
        }
    }) {
        Some(Json::Str(s)) if s.is("block") => Limit::Block,
        Some(Json::Str(s)) if s.is("throw") => Limit::Throw,
        _ => Limit::Pass,
    }
}

fn mock(c: &Obj) -> Mock {
    let mut m = Mock::new(&text(c.get("method")));
    if let Some(Json::Obj(h)) = c.get("headers") {
        m.headers =
            h.0.iter()
                .map(|(k, v)| (String::from_utf16_lossy(&k.0), text(Some(v))))
                .collect();
    }
    let body = match c.get("body") {
        None => String::new(),
        Some(Json::Obj(b)) => format!(
            "{}{}{}",
            text(b.get("prefix")),
            text(b.get("repeat")).repeat(num(b.get("n")) as usize),
            text(b.get("suffix"))
        ),
        b => text(b),
    };
    m.body = Some(if c.get("textThrows") == Some(&Json::Bool(true)) {
        Err("TypeError: body used".into())
    } else {
        Ok(body)
    });
    m.token = c.get("token").map(|t| text(Some(t)));
    m.now = c.get("now").map_or(1.8e12, |n| num(Some(n)));
    m.ingest_limit = limit(c, "INGEST_LIMIT");
    m.ip_limit = limit(c, "INGEST_IP_LIMIT");
    m.admin_limit = limit(c, "ADMIN_LIMIT");
    m.results = c
        .get("results")
        .map_or_else(VecDeque::new, |r| items(Some(r)).iter().cloned().collect())
        .into();
    m.first = c.get("first").cloned().into();
    m.db_throws = c.get("dbThrows") == Some(&Json::Bool(true));
    m
}

#[test]
fn requests_match_the_typescript_worker() {
    let f = fixture();
    let sqls: Vec<String> = items(f.get("sql")).iter().map(|s| text(Some(s))).collect();
    let cases = items(f.get("cases"));
    let mut failures = Vec::new();
    for c in cases {
        let Json::Obj(c) = c else { panic!("bad case") };
        let name = text(c.get("name"));
        let m = mock(c);
        let got = match block_on(api::handle(&m, &text(c.get("pathname")))) {
            Outcome::Assets => ("assets".to_string(), String::new()),
            Outcome::Json {
                status,
                body: Body::Text(t) | Body::Json(t),
            } => (status.to_string(), t),
        };
        let want = match c.get("status") {
            Some(Json::Num(s)) => (js::number_to_string(*s), text(c.get("response"))),
            _ => ("assets".to_string(), String::new()),
        };
        if got != want {
            failures.push(format!("{name}: answered {got:?}, TypeScript {want:?}"));
            continue;
        }
        let (got, want) = (
            show_calls(&m.calls()),
            expected_calls(items(c.get("calls")), &sqls),
        );
        if got != want {
            let at = got
                .iter()
                .zip(&want)
                .position(|(a, b)| a != b)
                .unwrap_or(got.len().min(want.len()));
            failures.push(format!(
                "{name}: call line {at} is {:?}, TypeScript {:?} ({} vs {} lines)",
                got.get(at),
                want.get(at),
                got.len(),
                want.len()
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} requests differ:\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n")
    );
    assert!(cases.len() > 900);
}

fn bits(v: Option<&Json>) -> u64 {
    u64::from_str_radix(&text(v), 16).expect("hex bits")
}

fn same_number(x: f64, want: u64) -> bool {
    x.to_bits() == want || (x.is_nan() && f64::from_bits(want).is_nan())
}

#[test]
fn built_ins_match_javascript() {
    let f = fixture();
    let mut failures = Vec::new();
    for n in items(f.get("numbers")) {
        let [x, s] = items(Some(n)) else { panic!() };
        let x = f64::from_bits(bits(Some(x)));
        if js::number_to_string(x) != text(Some(s)) {
            failures.push(format!(
                "String({x:e}) = {:?}, JavaScript {:?}",
                js::number_to_string(x),
                text(Some(s))
            ));
        }
    }
    for n in items(f.get("toNumber")) {
        let [s, x] = items(Some(n)) else { panic!() };
        let got = js::string_to_number(units(Some(s)));
        if !same_number(got, bits(Some(x))) {
            failures.push(format!(
                "Number({:?}) = {got}, JavaScript {}",
                units(Some(s)),
                f64::from_bits(bits(Some(x)))
            ));
        }
    }
    for p in items(f.get("parses")) {
        let [src, out] = items(Some(p)) else { panic!() };
        let got = js::parse(&text(Some(src))).map(|v| js::stringify(&v));
        let want = match out {
            Json::Null => None,
            s => Some(text(Some(s))),
        };
        if got != want {
            failures.push(format!(
                "JSON.stringify(JSON.parse({:?})) = {got:?}, JavaScript {want:?}",
                text(Some(src))
            ));
        }
    }
    let thrown = |v: &Json, t: Throw| matches!(v, Json::Obj(o) if o.get("throws").is_some_and(|n| units(Some(n)).is(t.name())));
    for c in items(f.get("conversions")) {
        let [src, string, number] = items(Some(c)) else {
            panic!()
        };
        let v = js::parse(&text(Some(src))).expect("conversion input parses");
        let ok = match js::to_string(&v) {
            Ok(s) => matches!(string, Json::Str(want) if *want == s),
            Err(t) => thrown(string, t),
        } && match js::to_number(Some(&v)) {
            Ok(x) => matches!(number, Json::Str(_)) && same_number(x, bits(Some(number))),
            Err(t) => thrown(number, t),
        };
        if !ok {
            failures.push(format!(
                "String/Number of {} = {:?} / {:?}, JavaScript {string:?} / {number:?}",
                text(Some(src)),
                js::to_string(&v),
                js::to_number(Some(&v))
            ));
        }
    }
    for p in items(f.get("stringifyPaths")) {
        let [src, want] = items(Some(p)) else {
            panic!()
        };
        let got = js::stringify_is_recursive(&js::parse(&text(Some(src))).expect("parses"));
        if Json::Bool(got) != *want {
            failures.push(format!(
                "JSON.stringify of {} recursive: {got}, V8 {want:?}",
                text(Some(src))
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
