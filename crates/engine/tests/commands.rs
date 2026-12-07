//! Port of tests/commands.test.ts.

mod common;

use brass_engine::actions::{buy, engage, set_draft_period};
use brass_engine::advance::{AdvanceOpts, advance_time, crank};
use brass_engine::commands::{Command, apply_command, parse_command};
use brass_engine::decimal::Decimal;
use brass_engine::derived::BuyItem;
use brass_engine::save::serialize;
use brass_engine::state::new_game;
use common::strip;
use serde_json::{Value, json};

fn adv(s: &mut brass_engine::state::GameState, secs: f64) {
    advance_time(s, secs, AdvanceOpts::default());
}

#[test]
fn a_recorded_command_list_replays_to_the_same_state_as_calling_the_engine_directly() {
    let mut a = new_game(7.0);
    let mut b = new_game(7.0);
    let mut log: Vec<Command> = Vec::new();
    let mut run = |a: &mut brass_engine::state::GameState, cmd: Command| {
        assert!(apply_command(a, &cmd), "{cmd:?}");
        log.push(cmd);
    };
    for _ in 0..20 {
        run(&mut a, Command::Crank { n: None });
    }
    run(
        &mut a,
        Command::Buy {
            item: BuyItem::Mainspring,
        },
    );
    for _ in 0..20 {
        crank(&mut b, 1.0);
    }
    buy(&mut b, &BuyItem::Mainspring);
    adv(&mut a, 120.0);
    adv(&mut b, 120.0);
    let tin = BuyItem::Sphere { hall: 0, sphere: 1 };
    run(&mut a, Command::Buy { item: tin });
    buy(&mut b, &tin);
    run(&mut a, Command::SetDraftPeriod { h: 0, i: 1, p: 2.0 });
    set_draft_period(&mut b, 0, 1, 2.0);
    run(&mut a, Command::Engage);
    engage(&mut b);
    adv(&mut a, 60.0);
    adv(&mut b, 60.0);
    assert_eq!(strip(&serialize(&a)), strip(&serialize(&b)));
    // And a fresh game fed the JSON log gives the same result.
    let mut c = new_game(7.0);
    let wire: Vec<Value> = serde_json::from_str(&serde_json::to_string(&log).unwrap()).unwrap();
    for (k, raw) in wire.iter().enumerate() {
        let cmd = parse_command(raw).expect("parses");
        apply_command(&mut c, &cmd);
        if k + 1 == 21 {
            adv(&mut c, 120.0);
        }
        if k + 1 == 24 {
            adv(&mut c, 60.0);
        }
    }
    assert_eq!(strip(&serialize(&c)), strip(&serialize(&a)));
}

#[test]
fn rejects_malformed_commands_and_changes_nothing() {
    let mut s = new_game(3.0);
    s.lumen = Decimal::from(1e6);
    let before = serialize(&s);
    for raw in [
        json!(null),
        json!(42),
        json!("engage"),
        json!({}),
        json!({"c": "nope"}),
        json!({"c": "buy"}),
        json!({"c": "buy", "item": {"kind": "sphere", "hall": 9, "sphere": 1}}),
        json!({"c": "buy", "item": {"kind": "mass", "hall": 0, "sphere": -1}}),
        json!({"c": "setGear", "h": 0, "i": 0, "slot": 0, "p": 4}),
        json!({"c": "setGear", "h": 0, "i": 99, "slot": 0, "p": 2}),
        json!({"c": "setGear", "h": 0, "i": 0, "slot": 0.5, "p": 2}),
        json!({"c": "setDraftPeriod", "h": 0, "i": 0, "p": "x"}),
        json!({"c": "toggleMount", "h": 4, "i": 0}),
        json!({"c": "applyPeriods", "h": 0, "idx": [0], "periods": []}),
        json!({"c": "applyPeriods", "h": 0, "idx": [12], "periods": [1]}),
        json!({"c": "auto", "key": "mass", "value": "yes"}),
        json!({"c": "auto", "key": "__proto__", "value": true}),
        json!({"c": "buyNode", "id": 7}),
        json!({"c": "startVigil", "id": {}}),
    ] {
        if let Some(cmd) = parse_command(&raw) {
            assert!(!apply_command(&mut s, &cmd), "{raw}");
        }
    }
    assert_eq!(serialize(&s), before);
}

#[test]
fn buy_all_mass_spends_evenly_cheapest_level_first() {
    let mut s = new_game(1.0);
    s.works.mainspring = true;
    s.halls[0].spheres[1].owned = true;
    s.halls[0].spheres[1].draft_mounted = true;
    s.lumen = Decimal::from(5000.0);
    assert!(apply_command(&mut s, &Command::BuyAllMass));
    let (a, b) = (
        s.halls[0].spheres[0].mass_level,
        s.halls[0].spheres[1].mass_level,
    );
    assert!(a > 0.0);
    assert!(b > 0.0);
    assert!(s.lumen.lt(Decimal::from(5000.0)));
}

/// Not in the TypeScript suite: the wire shape is the TypeScript one, key order included.
#[test]
fn commands_serialize_in_the_typescript_shape() {
    let cases = [
        (Command::Crank { n: None }, r#"{"c":"crank"}"#),
        (Command::Crank { n: Some(12.0) }, r#"{"c":"crank","n":12}"#),
        (
            Command::Buy {
                item: BuyItem::Sphere { hall: 0, sphere: 1 },
            },
            r#"{"c":"buy","item":{"kind":"sphere","hall":0,"sphere":1}}"#,
        ),
        (
            Command::SetGear {
                h: 0,
                i: 1,
                slot: 2,
                p: 3.0,
            },
            r#"{"c":"setGear","h":0,"i":1,"slot":2,"p":3}"#,
        ),
        (
            Command::ApplyPeriods {
                h: 1,
                idx: vec![0, 2],
                periods: vec![6.0, 9.0],
            },
            r#"{"c":"applyPeriods","h":1,"idx":[0,2],"periods":[6,9]}"#,
        ),
        (
            Command::Auto(brass_engine::commands::AutoSet::DawnMinStarlight(25.0)),
            r#"{"c":"auto","key":"dawnMinStarlight","value":25}"#,
        ),
        (
            Command::QueueEngage { on: true },
            r#"{"c":"queueEngage","on":true}"#,
        ),
    ];
    for (cmd, want) in cases {
        let got = serde_json::to_string(&cmd).unwrap();
        assert_eq!(got, want);
        let back: Command = serde_json::from_str(&got).unwrap();
        assert_eq!(back, cmd);
    }
}
