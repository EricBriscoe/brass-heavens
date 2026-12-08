//! Port of tests/save.test.ts, plus the error messages of the TypeScript loader.

use brass_engine::decimal::Decimal;
use brass_engine::save::{deserialize, export_string, import_string, serialize};
use brass_engine::state::{ResState, new_game};

#[test]
fn round_trips() {
    let mut s = new_game(42.0);
    s.lumen = Decimal::parse("1.5e420");
    s.codex.insert(
        "3:2",
        ResState {
            insight: 1234.0,
            discovered: true,
        },
    );
    s.brightest = f64::NEG_INFINITY;
    let back = deserialize(&serialize(&s)).unwrap();
    assert_eq!(back.lumen, s.lumen);
    assert_eq!(
        back.codex.get("3:2"),
        Some(&ResState {
            insight: 1234.0,
            discovered: true
        })
    );
    assert_eq!(back.brightest, f64::NEG_INFINITY);
    assert_eq!(serialize(&back), serialize(&s));
}

#[test]
fn the_age_clock_is_saved_once_it_runs_and_a_bad_one_is_refused() {
    // Saves from before Ages were timed have no clock: they load at zero and save back unchanged.
    let fresh = new_game(42.0);
    assert!(!serialize(&fresh).contains("ageTime"));
    assert_eq!(deserialize(&serialize(&fresh)).unwrap().age_time, 0.0);
    let mut s = new_game(42.0);
    s.age_time = 5400.5;
    let text = serialize(&s);
    assert_eq!(deserialize(&text).unwrap().age_time, 5400.5);
    assert_eq!(serialize(&deserialize(&text).unwrap()), text);
    for bad in ["-1", "\"long\"", "{\"$n\":\"Infinity\"}"] {
        let crafted = text.replace("\"ageTime\":5400.5", &format!("\"ageTime\":{bad}"));
        assert_ne!(crafted, text);
        assert_eq!(
            deserialize(&crafted).unwrap_err().0,
            "Save is damaged: ageTime",
            "{bad}"
        );
    }
}

#[test]
fn the_zenith_is_saved_once_it_is_raised_and_a_bad_one_is_refused() {
    let mut s = new_game(42.0);
    assert!(!serialize(&s).contains("zenith"));
    s.zenith = 7.0;
    let text = serialize(&s);
    let back = deserialize(&text).unwrap();
    assert_eq!(back.zenith, 7.0);
    assert_eq!(serialize(&back), text);
    for bad in ["0", "-1", "2.5", "\"x\""] {
        let crafted = text.replace("\"zenith\":7", &format!("\"zenith\":{bad}"));
        assert_ne!(crafted, text);
        assert_eq!(
            deserialize(&crafted).unwrap_err().0,
            "Save is damaged: zenith",
            "{bad}"
        );
    }
}

#[test]
fn vigil_ranks_are_saved_once_there_are_any_and_bad_ones_are_refused() {
    let mut s = new_game(42.0);
    assert!(!serialize(&s).contains("vigilRanks"));
    s.vigils_done.set("three");
    s.vigil_ranks.insert("three", 3.0);
    let text = serialize(&s);
    let back = deserialize(&text).unwrap();
    assert_eq!(back.vigil_ranks.get("three"), Some(&3.0));
    assert_eq!(serialize(&back), text);
    for bad in ["1", "6", "2.5", "\"x\""] {
        let crafted = text.replace("\"three\":3}", &format!("\"three\":{bad}}}"));
        assert_ne!(crafted, text);
        assert_eq!(
            deserialize(&crafted).unwrap_err().0,
            "Save is damaged: vigilRanks",
            "{bad}"
        );
    }
}

#[test]
fn export_import_round_trips_through_a_compressed_string() {
    let mut s = new_game(7.0);
    s.stats.crank_clicks = 99.0;
    let str = export_string(&s);
    assert!(!str.contains('{'));
    assert_eq!(import_string(&str).unwrap().stats.crank_clicks, 99.0);
}

#[test]
fn garbage_import_throws() {
    assert!(import_string("not a save").is_err());
    assert!(import_string("").is_err());
}

#[test]
fn a_structurally_invalid_save_throws() {
    assert!(deserialize(r#"{"version":1}"#).is_err());
    assert!(deserialize("[]").is_err());
}

#[test]
fn a_save_from_a_newer_version_is_refused() {
    let mut raw: serde_json::Value = serde_json::from_str(&serialize(&new_game(1.0))).unwrap();
    raw["version"] = 999.into();
    let err = deserialize(&raw.to_string()).unwrap_err();
    assert!(err.0.contains("newer"));
}

#[test]
fn error_messages_match_the_typescript_loader() {
    let fresh = serialize(&new_game(1.0));
    let with = |f: &dyn Fn(&mut serde_json::Value)| {
        let mut v: serde_json::Value = serde_json::from_str(&fresh).unwrap();
        f(&mut v);
        deserialize(&v.to_string()).unwrap_err().0
    };
    assert_eq!(
        deserialize("[]").unwrap_err().0,
        "Not a Brass Heavens save."
    );
    assert_eq!(
        deserialize(r#"{"version":"1"}"#).unwrap_err().0,
        "Not a Brass Heavens save."
    );
    assert_eq!(
        deserialize(r#"{"version":1}"#).unwrap_err().0,
        "Save is damaged: missing lumen"
    );
    assert_eq!(
        with(&|v| {
            v.as_object_mut().unwrap().remove("seed");
        }),
        "Save is damaged: missing seed"
    );
    assert_eq!(
        with(&|v| v["halls"].as_array_mut().unwrap().truncate(3)),
        "Save is damaged: halls"
    );
    assert_eq!(
        with(&|v| v["lumen"] = true.into()),
        "Save is damaged: lumen"
    );
    assert_eq!(
        with(&|v| v["lumen"] = "lots".into()),
        "[DecimalError] Invalid argument: lots"
    );
    assert_eq!(
        with(&|v| v["lumenNight"] = "NaN".into()),
        "Save is damaged: lumenNight"
    );
    assert_eq!(
        with(&|v| v["halls"][1]["spheres"][3]["massLevel"] = "2".into()),
        "Save is damaged: spheres"
    );
}

#[test]
fn missing_keys_are_filled_from_a_new_game_and_gears_padded_to_the_depth() {
    let mut v: serde_json::Value = serde_json::from_str(&serialize(&new_game(5.0))).unwrap();
    let o = v.as_object_mut().unwrap();
    o.remove("lumenNight");
    o.remove("night");
    o["works"] = serde_json::json!({"depth": 3});
    o["settings"] = serde_json::json!({"volume": 0.25});
    o["seed"] = 77.into();
    let s = deserialize(&v.to_string()).unwrap();
    assert!(s.lumen_night.is_zero());
    assert_eq!(s.night, 1.0);
    assert_eq!(s.works.depth, 3.0);
    assert!(!s.works.mainspring);
    assert_eq!(s.settings.volume, 0.25);
    assert!(s.settings.offline);
    assert_eq!(s.seed, 77.0);
    assert_eq!(s.halls[2].spheres[9].gears, vec![1.0, 1.0, 1.0]);
}

/// tests/save.test.ts, "damaged or crafted saves (security review)".
fn with_depth(depth: serde_json::Value) -> String {
    let mut v: serde_json::Value = serde_json::from_str(&serialize(&new_game(1.0))).unwrap();
    v["works"]["depth"] = depth;
    v.to_string()
        .replace(r#""depth":"INF""#, r#""depth":{"$n":"Infinity"}"#)
}

#[test]
fn rejects_a_gear_train_depth_outside_the_game() {
    for d in [
        serde_json::json!(50),
        serde_json::json!("INF"),
        serde_json::json!(2.5),
    ] {
        let err = deserialize(&with_depth(d.clone())).expect_err(&d.to_string());
        assert!(err.0.contains("Save is damaged"), "{d}: {err}");
    }
}

/// Not in the TypeScript suite: the exact bounds and message, and the check's place in the order
/// of checks (after the halls, before the numbers).
#[test]
fn the_gear_train_depth_check_matches_typescript() {
    for (d, ok) in [
        (serde_json::json!(0), false),
        (serde_json::json!(1), true),
        (serde_json::json!(7), true),
        (serde_json::json!(8), false),
        (serde_json::json!(-1), false),
        (serde_json::json!(null), false),
        (serde_json::json!("3"), false),
        (serde_json::json!(1e300), false),
    ] {
        let got = deserialize(&with_depth(d.clone()));
        if ok {
            assert!(got.is_ok(), "{d}: {:?}", got.err());
        } else {
            assert_eq!(
                got.err().map(|e| e.0).as_deref(),
                Some("Save is damaged: works"),
                "{d}"
            );
        }
    }
    let mut v: serde_json::Value =
        serde_json::from_str(&with_depth(serde_json::json!(50))).unwrap();
    v["lumen"] = "lots".into();
    assert_eq!(
        deserialize(&v.to_string()).unwrap_err().0,
        "Save is damaged: works"
    );
    // A null works has no depth to check; it fails later (TypeScript: a TypeError on `works.depth`).
    let mut v: serde_json::Value = serde_json::from_str(&serialize(&new_game(1.0))).unwrap();
    v["works"] = serde_json::json!(null);
    assert_eq!(
        deserialize(&v.to_string()).unwrap_err().0,
        "Save is damaged: works"
    );
}
