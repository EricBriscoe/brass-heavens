//! Saves made by the TypeScript engine load in Rust exactly as they load in TypeScript, broken
//! saves fail with the same messages, and saves made in Rust are pinned in
//! `fixtures/rust_saves.json`, which loaded identically in TypeScript (checked with
//! `scripts/fixtures/check-rust-saves.ts` at de95a17).
//!
//! `fixtures/saves.json` was recorded with a TypeScript script (`scripts/fixtures/saves.ts` at
//! de95a17); neither script is kept. Pin new Rust saves with
//! `UPDATE_FIXTURES=1 cargo test -p brass-engine --test save_fixtures`.

use brass_engine::actions::engage;
use brass_engine::advance::{AdvanceOpts, advance_time};
use brass_engine::automation::auto_buy;
use brass_engine::harmonist::{Goal, harmonize};
use brass_engine::prestige::dawn;
use brass_engine::save::{deserialize, export_string, import_string, serialize};
use brass_engine::state::GameState;
use serde_json::{Value, json};

fn fixtures() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/saves.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_else(|| panic!("{k}"))
}

#[test]
fn typescript_saves_load_as_in_typescript() {
    let f = fixtures();
    for sv in f["saves"].as_array().unwrap() {
        let name = text(sv, "name");
        let s = deserialize(text(sv, "save")).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(serialize(&s), text(sv, "canonical"), "{name}: reserialized");
        let imported = import_string(text(sv, "export")).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(
            serialize(&imported),
            text(sv, "canonical"),
            "{name}: imported"
        );
        assert_eq!(
            export_string(&s),
            text(sv, "export"),
            "{name}: export string"
        );
    }
}

/// TypeScript errors that are not the loader's own messages, and what Rust says instead.
fn rust_message(name: &str, ts: &str) -> String {
    match name {
        "not json" => "Expected".into(), // serde_json's wording differs; only the failure matters
        "older" => "Save is damaged: version".into(), // TypeScript: a TypeError from a missing migration
        _ => ts.into(),
    }
}

#[test]
fn broken_saves_fail_with_the_typescript_messages() {
    let f = fixtures();
    for e in f["errors"].as_array().unwrap() {
        let name = text(e, "name");
        let ts = text(e, "error");
        let got = deserialize(text(e, "input")).expect_err(name).0;
        let want = rust_message(name, ts);
        if name == "not json" {
            assert!(!got.is_empty(), "{name}");
        } else {
            assert_eq!(got, want, "{name}");
        }
    }
    for e in f["imports"].as_array().unwrap() {
        let name = text(e, "name");
        let got = import_string(text(e, "input"));
        match e["error"].as_str() {
            None => assert!(got.is_ok(), "{name}"),
            Some(msg) => assert_eq!(got.unwrap_err().0, msg, "{name}"),
        }
    }
}

/// States played on by the Rust engine, starting from the TypeScript saves.
fn rust_states() -> Vec<(String, GameState)> {
    let f = fixtures();
    let mut out = Vec::new();
    for sv in f["saves"].as_array().unwrap().iter().take(3) {
        let name = text(sv, "name");
        let mut s = deserialize(text(sv, "save")).unwrap();
        s.works.mainspring = true;
        for h in 0..4 {
            if s.halls[h].owned && s.halls[h].spheres.iter().any(|x| x.owned) {
                harmonize(&mut s, h, 400.0, Goal::Income, 300.0, None);
            }
        }
        engage(&mut s);
        let mut hook = auto_buy;
        advance_time(
            &mut s,
            1500.0,
            AdvanceOpts {
                on_segment: Some(&mut hook),
                ..AdvanceOpts::default()
            },
        );
        if name == "mid" {
            s.flags.set("dawnOpen");
            dawn(&mut s, None);
            advance_time(&mut s, 300.0, AdvanceOpts::default());
        }
        s.events.clear();
        out.push((format!("rust {name}"), s));
    }
    out
}

#[test]
fn rust_saves_are_pinned_for_the_typescript_check() {
    let saves: Vec<Value> = rust_states()
        .iter()
        .map(|(name, s)| json!({"name": name, "save": serialize(s), "export": export_string(s)}))
        .collect();
    let body = serde_json::to_string_pretty(&json!({ "saves": saves })).unwrap() + "\n";
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/rust_saves.json"
    );
    if std::env::var_os("UPDATE_FIXTURES").is_some() {
        std::fs::write(path, &body).unwrap();
    }
    let pinned = std::fs::read_to_string(path).expect("run with UPDATE_FIXTURES=1 to create it");
    assert_eq!(
        pinned, body,
        "Rust saves changed: if that is intended (the save format must stay what TypeScript wrote), rerun with UPDATE_FIXTURES=1"
    );
    // And they load back in Rust.
    for v in &saves {
        let s = deserialize(text(v, "save")).unwrap();
        assert_eq!(serialize(&s), text(v, "save"));
        assert_eq!(
            serialize(&import_string(text(v, "export")).unwrap()),
            text(v, "save")
        );
    }
}
