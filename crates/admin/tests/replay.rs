//! The replay viewer's core: timelines from snapshots and logged commands, and a re-simulation
//! that matches the real game between snapshots.

use brass_admin::api::{EventRow, SnapRow};
use brass_admin::replay::{Replayer, acts_from, build_timeline, pos_of};
use brass_engine::advance::{AdvanceOpts, advance_time};
use brass_engine::automation::auto_buy;
use brass_engine::commands::{Command, apply_command};
use brass_engine::save::{export_string, import_string};
use brass_engine::state::{GameState, new_game};
use std::collections::HashMap;

fn snap(id: &str, at: f64, gt: f64) -> SnapRow {
    SnapRow {
        id: id.into(),
        session_id: "s".into(),
        at,
        gt,
        reason: Some("periodic".into()),
        night: None,
        age: None,
        play: None,
        size: None,
    }
}

fn ev(id: &str, kind: &str, at: f64, gt: f64, data: Option<&str>) -> EventRow {
    EventRow {
        id: id.into(),
        session_id: "s".into(),
        kind: kind.into(),
        at,
        gt,
        data: data.map(str::to_string),
    }
}

fn act(id: &str, at: f64, gt: f64, cmd: &Command, src: &str) -> EventRow {
    let mut v = serde_json::to_value(cmd).unwrap();
    v["src"] = src.into();
    ev(id, "act", at, gt, Some(&v.to_string()))
}

#[test]
fn acts_are_well_formed_commands_in_time_order() {
    let events = vec![
        ev(
            "b",
            "act",
            20.0,
            2.0,
            Some(r#"{"c":"buy","item":{"kind":"mainspring"}}"#),
        ),
        ev(
            "a",
            "act",
            10.0,
            1.0,
            Some(r#"{"c":"crank","n":3,"src":"auto"}"#),
        ),
        ev("c", "act", 30.0, 3.0, Some(r#"{"c":"nonsense"}"#)),
        ev("d", "act", 40.0, 4.0, Some("not json")),
        ev("e", "ui", 50.0, 5.0, Some(r#"{"what":"tab"}"#)),
        ev("f", "act", 60.0, 6.0, None),
    ];
    let acts = acts_from(&events);
    let ids: Vec<&str> = acts.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(ids, ["a", "b"]);
    assert_eq!(acts[0].cmd, Command::Crank { n: Some(3.0) });
    assert_eq!(acts[0].src, "auto");
    assert_eq!(acts[1].src, "player");
}

#[test]
fn segments_span_to_the_next_snapshot_or_the_last_record() {
    let snaps = vec![
        snap("s2", 2000.0, 100.0),
        snap("s1", 1000.0, 40.0),
        snap("s3", 3000.0, 5.0),
    ];
    let events = vec![
        ev("x", "metric", 2500.0, 130.0, None),
        ev("y", "metric", 3500.0, 25.0, None),
    ];
    let tl = build_timeline(&snaps, &events);
    let spans: Vec<(&str, f64, f64)> = tl
        .segments
        .iter()
        .map(|s| (s.snap.id.as_str(), s.start, s.span))
        .collect();
    // s1→s2 by game time; s2 ended in a reset (s3 is earlier), so it runs to its last record; s3 to the last record.
    assert_eq!(
        spans,
        [("s1", 0.0, 60.0), ("s2", 60.0, 30.0), ("s3", 90.0, 20.0)]
    );
    assert_eq!(tl.end, 110.0);
    assert_eq!(pos_of(&tl, 2500.0, 130.0), 90.0);
    assert_eq!(pos_of(&tl, 2500.0, 500.0), 90.0, "clamped to the segment");
    assert_eq!(pos_of(&tl, 500.0, 10.0), 0.0, "before the first snapshot");
    assert_eq!(pos_of(&tl, 3200.0, 7.0), 92.0);
}

/// Plays a real game the way the replay re-simulates it, logging commands and two snapshots.
struct Played {
    snaps: Vec<SnapRow>,
    events: Vec<EventRow>,
    saves: HashMap<String, String>,
    end: GameState,
}

fn run(s: &mut GameState, dt: f64) {
    if dt > 1e-9 {
        let mut hook = auto_buy;
        advance_time(
            s,
            dt,
            AdvanceOpts {
                on_segment: Some(&mut hook),
                segment_sec: Some(f64::max(1.0, dt / 2000.0)),
                ..AdvanceOpts::default()
            },
        );
    }
}

fn play() -> Played {
    let mut s = new_game(7.0);
    let mut saves = HashMap::new();
    let mut snaps = vec![];
    let mut events = vec![];
    saves.insert("a".to_string(), export_string(&s));
    snaps.push(snap("a", 1000.0, s.clock));
    let script: [(f64, Command); 3] = [
        (0.5, Command::Crank { n: Some(20.0) }),
        (
            1.0,
            Command::Buy {
                item: brass_engine::derived::BuyItem::Mainspring,
            },
        ),
        (12.0, Command::Crank { n: Some(5.0) }),
    ];
    for (k, (gt, cmd)) in script.iter().enumerate() {
        let dt = gt - s.clock;
        run(&mut s, dt);
        assert!(apply_command(&mut s, cmd), "{cmd:?} applies");
        events.push(act(
            &format!("act{k}"),
            1000.0 + gt * 1000.0,
            s.clock,
            cmd,
            "player",
        ));
    }
    let dt = 40.0 - s.clock;
    run(&mut s, dt);
    saves.insert("b".to_string(), export_string(&s));
    snaps.push(snap("b", 41_000.0, s.clock));
    let dt = 50.0 - s.clock;
    run(&mut s, dt);
    events.push(ev("m", "metric", 51_000.0, s.clock, None));
    Played {
        snaps,
        events,
        saves,
        end: s,
    }
}

fn loader(saves: &HashMap<String, String>) -> impl FnMut(&str) -> Result<GameState, String> + '_ {
    move |id| import_string(saves.get(id).ok_or("missing")?).map_err(|e| e.0)
}

#[test]
fn a_replay_reaches_the_next_snapshot_without_drift() {
    let p = play();
    let tl = build_timeline(&p.snaps, &p.events);
    assert_eq!(tl.end, 50.0);
    let mut r = Replayer::new(tl);
    r.seek(0.0, &mut loader(&p.saves)).unwrap();
    assert_eq!(r.state.as_ref().unwrap().clock, 0.0);
    // Cross the snapshot at 40 s: resync, and the re-simulation matched it.
    r.step(45.0, &mut loader(&p.saves)).unwrap();
    assert_eq!(r.resyncs, 1);
    assert_eq!(r.last_drift, Some(0.0));
    assert_eq!(r.pos, 45.0);
    r.step(100.0, &mut loader(&p.saves)).unwrap();
    assert_eq!(r.pos, 50.0, "stops at the end");
    assert_eq!(
        export_string(r.state.as_ref().unwrap()),
        export_string(&p.end)
    );
}

#[test]
fn seeking_back_and_forth_gives_the_same_state_as_one_seek() {
    let p = play();
    let tl = build_timeline(&p.snaps, &p.events);
    let mut once = Replayer::new(tl.clone());
    once.seek(20.0, &mut loader(&p.saves)).unwrap();
    let mut twice = Replayer::new(tl);
    twice.seek(35.0, &mut loader(&p.saves)).unwrap();
    twice.seek(20.0, &mut loader(&p.saves)).unwrap();
    assert_eq!(
        export_string(once.state.as_ref().unwrap()),
        export_string(twice.state.as_ref().unwrap())
    );
    assert!(
        once.state.as_ref().unwrap().works.mainspring,
        "the logged purchase was applied"
    );
}

#[test]
fn a_move_names_the_snapshots_it_will_load() {
    let p = play();
    let tl = build_timeline(&p.snaps, &p.events);
    let mut r = Replayer::new(tl);
    assert_eq!(r.needs_seek(45.0), ["b"]);
    assert_eq!(r.needs_seek(-5.0), ["a"]);
    assert_eq!(
        r.needs_step(10.0),
        ["a"],
        "nothing loaded yet: a step seeks"
    );
    r.seek(10.0, &mut loader(&p.saves)).unwrap();
    assert!(r.needs_step(5.0).is_empty());
    assert_eq!(r.needs_step(35.0), ["b"]);
}

#[test]
fn an_empty_timeline_does_nothing() {
    let tl = build_timeline(&[], &[]);
    let mut r = Replayer::new(tl);
    let mut never = |_: &str| -> Result<GameState, String> { panic!("no snapshots to load") };
    r.seek(10.0, &mut never).unwrap();
    r.step(10.0, &mut never).unwrap();
    assert!(r.state.is_none());
    assert!(r.needs_seek(0.0).is_empty());
}
