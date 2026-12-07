//! Validation for the playtest API (`worker/schema.ts`). Pure: runs in the Worker and in unit tests.

use crate::js::{self, JsStr, Json, Obj};

pub const MAX_BODY: usize = 256 * 1024;
pub const MAX_RECS: usize = 500;

/// One telemetry record: `{ i, k, at, gt, d? }`.
#[derive(Debug, PartialEq)]
pub struct Rec {
    pub i: String,
    pub k: String,
    pub at: f64,
    pub gt: f64,
    /// `None` when the record had no `d` (JavaScript's `undefined`).
    pub d: Option<Json>,
}

/// A validated `POST /api/ingest` body.
#[derive(Debug, PartialEq)]
pub struct Batch {
    pub player: String,
    pub session: String,
    pub build: JsStr,
    pub name: Option<JsStr>,
    pub device: Option<Obj>,
    pub recs: Vec<Rec>,
}

/// JavaScript's `.length` of a string.
pub fn js_len(s: &str) -> usize {
    s.encode_utf16().count()
}

fn is_word(u: u16) -> bool {
    u8::try_from(u).is_ok_and(|c| c.is_ascii_alphanumeric() || c == b'_')
}

/// `/^[\w.:-]{1,64}$/`: player, session, record, snapshot ids.
pub fn is_id(s: &JsStr) -> bool {
    (1..=64).contains(&s.len())
        && s.0.iter().all(|&u| {
            is_word(u) || u == u16::from(b'.') || u == u16::from(b':') || u == u16::from(b'-')
        })
}

/// `/^[a-z][a-zA-Z]{0,23}$/`: record kinds.
fn is_kind(s: &JsStr) -> bool {
    let letter = |u: &u16| u8::try_from(*u).is_ok_and(|c| c.is_ascii_alphabetic());
    (1..=24).contains(&s.len())
        && u8::try_from(s.0[0]).is_ok_and(|c| c.is_ascii_lowercase())
        && s.0.iter().all(letter)
}

/// `/^\w{1,16}$/`: device keys.
fn is_device_key(s: &JsStr) -> bool {
    (1..=16).contains(&s.len()) && s.0.iter().all(|&u| is_word(u))
}

/// An id as a Rust string (ids are ASCII).
fn id(v: Option<&Json>) -> Option<String> {
    match v {
        Some(Json::Str(s)) if is_id(s) => Some(String::from_utf16_lossy(&s.0)),
        _ => None,
    }
}

fn finite(v: Option<&Json>) -> Option<f64> {
    match v {
        Some(Json::Num(x)) if x.is_finite() => Some(*x),
        _ => None,
    }
}

fn parse_rec(x: Json) -> Option<Rec> {
    let Json::Obj(mut x) = x else { return None };
    let i = id(x.get("i"))?;
    let k = match x.get("k") {
        Some(Json::Str(k)) if is_kind(k) => String::from_utf16_lossy(&k.0),
        _ => return None,
    };
    let at = js::math_round(finite(x.get("at"))?);
    let gt = finite(x.get("gt"))?;
    Some(Rec {
        i,
        k,
        at,
        gt,
        d: x.take("d"),
    })
}

fn parse_device(x: Option<&Json>) -> Option<Obj> {
    let Some(Json::Obj(x)) = x else { return None };
    let mut out = Vec::new();
    for (k, v) in x.ordered().into_iter().take(12) {
        // `out[k] = v` with k = "__proto__" calls the prototype setter, which ignores primitives.
        if !is_device_key(k) || k.is("__proto__") {
            continue;
        }
        let v = match v {
            Json::Bool(b) => Json::Bool(*b),
            Json::Num(n) if n.is_finite() => Json::Num(*n),
            Json::Str(s) => Json::Str(s.prefix(40)),
            _ => continue,
        };
        out.push((k.clone(), v));
    }
    Some(Obj::new(out))
}

/// `parseBatch`: the batch, or the error the API answers with (400, or 413 for "too large").
pub fn parse_batch(body: &str) -> Result<Batch, &'static str> {
    if js_len(body) > MAX_BODY {
        return Err("too large");
    }
    let Some(x) = js::parse(body) else {
        return Err("not JSON");
    };
    let Json::Obj(mut x) = x else {
        return Err("bad version");
    };
    if !matches!(x.get("v"), Some(Json::Num(v)) if *v == 1.0) {
        return Err("bad version");
    }
    let (Some(player), Some(session)) = (id(x.get("player")), id(x.get("session"))) else {
        return Err("bad ids");
    };
    let recs = match x.take("recs") {
        Some(Json::Arr(mut recs)) if recs.0.len() <= MAX_RECS => std::mem::take(&mut recs.0),
        _ => return Err("bad records"),
    };
    let recs = recs.into_iter().filter_map(parse_rec).collect();
    let name = match x.get("name") {
        Some(Json::Str(s)) => Some(s.trim().prefix(40)).filter(|n| !n.is_empty()),
        _ => None,
    };
    let build = match x.get("build") {
        Some(Json::Str(s)) => s.prefix(40),
        _ => JsStr::default(),
    };
    Ok(Batch {
        player,
        session,
        build,
        name,
        device: parse_device(x.get("device")),
        recs,
    })
}

/// Constant-time check of `Authorization: Bearer <token>`.
pub fn check_admin(authorization: Option<&str>, token: Option<&str>) -> bool {
    let Some(want) = token.filter(|t| !t.is_empty()) else {
        return false;
    };
    let Some(given) = authorization.unwrap_or("").strip_prefix("Bearer ") else {
        return false;
    };
    let (given, want) = (given.as_bytes(), want.as_bytes());
    let mut diff = given.len() ^ want.len();
    for (i, w) in want.iter().enumerate() {
        diff = std::hint::black_box(diff | usize::from(w ^ given.get(i).copied().unwrap_or(0)));
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::js::stringify;
    use serde_json::{Value, json};

    fn rec(over: Value) -> Value {
        let mut r = json!({ "i": "s1.1", "k": "act", "at": 1_800_000_000_000u64, "gt": 12.5, "d": { "c": "crank" } });
        r.as_object_mut()
            .unwrap()
            .extend(over.as_object().unwrap().clone());
        r
    }

    fn batch(over: Value) -> Value {
        let mut b = json!({ "v": 1, "player": "p-0123456789abcdef", "session": "s-0123456789abcdef", "build": "abc", "recs": [rec(json!({}))] });
        b.as_object_mut()
            .unwrap()
            .extend(over.as_object().unwrap().clone());
        b
    }

    fn parse(v: Value) -> Result<Batch, &'static str> {
        parse_batch(&v.to_string())
    }

    fn text(s: &JsStr) -> String {
        String::from_utf16(&s.0).unwrap()
    }

    // tests/worker.test.ts — "ingest validation"

    #[test]
    fn accepts_a_well_formed_batch() {
        let b = parse(batch(json!({ "name": "Sam", "device": { "mobile": true, "w": 390, "h": 844, "browser": "Chrome" } }))).unwrap();
        assert_eq!(b.recs.len(), 1);
        assert_eq!(b.name.as_ref().map(text).as_deref(), Some("Sam"));
        assert_eq!(b.player, "p-0123456789abcdef");
        assert_eq!(b.session, "s-0123456789abcdef");
        assert_eq!(text(&b.build), "abc");
        assert_eq!(
            b.recs[0],
            Rec {
                i: "s1.1".into(),
                k: "act".into(),
                at: 1.8e12,
                gt: 12.5,
                d: crate::js::parse(r#"{"c":"crank"}"#)
            }
        );
    }

    #[test]
    fn rejects_bodies_over_the_size_cap() {
        assert_eq!(parse_batch(&"x".repeat(MAX_BODY + 1)), Err("too large"));
        // The cap counts UTF-16 units, as JavaScript's `length` does: 'é' is one unit but two bytes.
        let padded = |pad: &str| batch(json!({ "build": pad })).to_string();
        let room = MAX_BODY - padded("").len();
        assert!(parse_batch(&padded(&"é".repeat(room))).is_ok());
        assert_eq!(
            parse_batch(&padded(&"é".repeat(room + 1))),
            Err("too large")
        );
    }

    #[test]
    fn rejects_malformed_json_wrong_versions_and_bad_ids() {
        assert_eq!(parse_batch("{"), Err("not JSON"));
        assert_eq!(parse_batch("[]"), Err("bad version"));
        assert_eq!(parse(batch(json!({ "v": 2 }))), Err("bad version"));
        assert_eq!(parse(batch(json!({ "player": "" }))), Err("bad ids"));
        assert_eq!(
            parse(batch(json!({ "player": "x".repeat(100) }))),
            Err("bad ids")
        );
        assert_eq!(parse(batch(json!({ "session": 7 }))), Err("bad ids"));
        assert_eq!(parse_batch("null"), Err("bad version"));
        assert_eq!(parse(batch(json!({ "v": "1" }))), Err("bad version"));
        assert!(
            parse_batch(
                &batch(json!({}))
                    .to_string()
                    .replace("\"v\":1", "\"v\":1.0e0")
            )
            .is_ok()
        );
        assert_eq!(parse(batch(json!({ "player": "a b" }))), Err("bad ids"));
        assert_eq!(parse(batch(json!({ "player": "é" }))), Err("bad ids"));
        assert_eq!(parse(batch(json!({ "player": "a\n" }))), Err("bad ids"));
        assert!(parse(batch(json!({ "player": "A_z.0:9-" }))).is_ok());
        assert_eq!(parse(batch(json!({ "recs": {} }))), Err("bad records"));
        assert_eq!(parse(batch(json!({ "recs": null }))), Err("bad records"));
    }

    #[test]
    fn drops_wrong_type_records_but_keeps_the_good_ones() {
        let recs = json!([
            rec(json!({})),
            rec(json!({ "k": 7 })),
            rec(json!({ "at": "now" })),
            rec(json!({ "i": "" })),
            rec(json!({ "k": "x".repeat(40) })),
            rec(json!({ "i": "s1.2" }))
        ]);
        let b = parse(batch(json!({ "recs": recs }))).unwrap();
        assert_eq!(
            b.recs.iter().map(|r| r.i.as_str()).collect::<Vec<_>>(),
            ["s1.1", "s1.2"]
        );
    }

    #[test]
    fn rejects_too_many_records_and_trims_long_names() {
        let many: Vec<Value> = (0..2001)
            .map(|n| rec(json!({ "i": format!("s.{n}") })))
            .collect();
        assert_eq!(parse(batch(json!({ "recs": many }))), Err("bad records"));
        let b = parse(batch(json!({ "name": format!("  {}  ", "n".repeat(80)) }))).unwrap();
        assert_eq!(b.name.unwrap().len(), 40);
    }

    // Beyond tests/worker.test.ts: what parseBatch does without saying so.

    #[test]
    fn record_kinds_times_and_data() {
        let recs = json!([
            rec(json!({ "k": "a" })),
            rec(json!({ "k": "abcdefghijklmnopqrstuvwx" })),
            rec(json!({ "k": "abcdefghijklmnopqrstuvwxy" })),
            rec(json!({ "k": "Act" })),
            rec(json!({ "k": "a1" })),
            rec(json!({ "at": 2.5, "gt": -1 })),
            rec(json!({ "at": -2.5 })),
            rec(json!({ "gt": null })),
            "not a record",
            [1],
            null,
        ]);
        let b = parse(batch(json!({ "recs": recs }))).unwrap();
        assert_eq!(
            b.recs.iter().map(|r| r.k.as_str()).collect::<Vec<_>>(),
            ["a", "abcdefghijklmnopqrstuvwx", "act", "act"]
        );
        assert_eq!((b.recs[2].at, b.recs[2].gt), (3.0, -1.0));
        assert_eq!(b.recs[3].at, -2.0);

        let mut no_d = rec(json!({}));
        no_d.as_object_mut().unwrap().remove("d");
        let b = parse(batch(json!({ "recs": [no_d, rec(json!({ "d": null }))] }))).unwrap();
        assert_eq!(b.recs[0].d, None);
        assert_eq!(b.recs[1].d, Some(Json::Null));
        // 1e400 is Infinity, which is not a finite number.
        let b = parse_batch(
            &batch(json!({}))
                .to_string()
                .replace("\"gt\":12.5", "\"gt\":1e400"),
        )
        .unwrap();
        assert!(b.recs.is_empty());
    }

    #[test]
    fn names_and_builds() {
        let b = parse(batch(json!({ "name": " \u{a0}\u{feff} ", "build": 7 }))).unwrap();
        assert_eq!(b.name, None);
        assert_eq!(text(&b.build), "");
        let b = parse(batch(json!({ "name": 5 }))).unwrap();
        assert_eq!(b.name, None);
        let b = parse(batch(
            json!({ "build": "b".repeat(50), "name": format!("{}🎡", "n".repeat(39)) }),
        ))
        .unwrap();
        assert_eq!(b.build.len(), 40);
        // slice(0, 40) cuts the wheel in half, as JavaScript does.
        assert_eq!(b.name.unwrap().0[39], 0xd83c);
        let b = parse(batch(json!({}))).unwrap();
        assert_eq!(b.name, None);
        assert_eq!(b.device, None);
    }

    #[test]
    fn devices_keep_twelve_entries_of_simple_values() {
        let device = |src: &str| {
            let body =
                batch(json!({}))
                    .to_string()
                    .replacen('{', &format!("{{\"device\":{src},"), 1);
            parse_batch(&body)
                .unwrap()
                .device
                .map(|d| stringify(&Json::Obj(d)))
        };
        assert_eq!(device("null"), None);
        assert_eq!(device("[1]"), None);
        assert_eq!(device("{}").as_deref(), Some("{}"));
        assert_eq!(
            device(r#"{"b":true,"n":1.5,"s":"x","o":{},"a":[],"z":null,"bad-key":1,"":1,"seventeen_chars__":1,"9":"nine","1":1,"__proto__":"p","inf":1e400}"#).as_deref(),
            // Integer keys enumerate first; only the first twelve entries count, kept or not.
            Some(r#"{"1":1,"9":"nine","b":true,"n":1.5,"s":"x"}"#)
        );
        assert_eq!(
            device(&format!(r#"{{"s":"{}"}}"#, "y".repeat(50))),
            Some(format!(r#"{{"s":"{}"}}"#, "y".repeat(40)))
        );
        let thirteen: Vec<String> = (0..13).map(|n| format!("\"k{n}\":{n}")).collect();
        let twelve: Vec<String> = (0..12).map(|n| format!("\"k{n}\":{n}")).collect();
        assert_eq!(
            device(&format!("{{{}}}", thirteen.join(","))),
            Some(format!("{{{}}}", twelve.join(",")))
        );
    }

    #[test]
    fn ids() {
        for ok in ["a", "A_z.0:9-", &"x".repeat(64)] {
            assert!(is_id(&JsStr::new(ok)), "{ok}");
        }
        for bad in ["", "a b", "é", "a/b", "a\n", &"x".repeat(65)] {
            assert!(!is_id(&JsStr::new(bad)), "{bad}");
        }
    }

    // tests/worker.test.ts — "admin auth"

    #[test]
    fn accepts_only_the_exact_bearer_token() {
        assert!(!check_admin(None, Some("secret-token-123")));
        assert!(!check_admin(Some("Bearer wrong"), Some("secret-token-123")));
        assert!(!check_admin(
            Some("Bearer secret-token-12"),
            Some("secret-token-123")
        ));
        assert!(check_admin(
            Some("Bearer secret-token-123"),
            Some("secret-token-123")
        ));
        assert!(!check_admin(Some("Bearer secret-token-123"), None));
        assert!(!check_admin(Some("Bearer "), Some("")));
        assert!(!check_admin(
            Some("Bearer secret-token-1234"),
            Some("secret-token-123")
        ));
        assert!(!check_admin(
            Some("bearer secret-token-123"),
            Some("secret-token-123")
        ));
        assert!(!check_admin(
            Some("secret-token-123"),
            Some("secret-token-123")
        ));
        assert!(check_admin(Some("Bearer tökén"), Some("tökén")));
    }

    #[test]
    fn rejects_batches_over_500_records() {
        // tests/worker.test.ts: "ingest limits (security review)".
        let recs = |n: usize| -> Vec<serde_json::Value> {
            (0..n)
                .map(|n| json!({ "i": format!("s.{n}"), "k": "act", "at": 1, "gt": 0, "d": {} }))
                .collect()
        };
        let body = |n| {
            json!({ "v": 1, "player": "player-1", "session": "s", "build": "b", "recs": recs(n) })
                .to_string()
        };
        assert_eq!(parse_batch(&body(501)).err(), Some("bad records"));
        assert_eq!(parse_batch(&body(500)).map(|b| b.recs.len()), Ok(500));
    }
}
