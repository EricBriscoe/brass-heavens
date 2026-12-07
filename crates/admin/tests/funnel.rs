//! Ported from tests/replay.test.ts ("milestone funnel").

use brass_admin::api::MilestoneRow;
use brass_admin::funnel::{PACING, funnel};
use serde_json::json;

fn m(p: &str, id: &str, play: f64, late: bool) -> MilestoneRow {
    let data = if late {
        json!({ "id": id, "play": play, "late": true })
    } else {
        json!({ "id": id, "play": play })
    };
    MilestoneRow {
        player_id: p.into(),
        data: Some(data.to_string()),
        gt: 0.0,
        at: 0.0,
    }
}

#[test]
fn counts_who_reached_each_milestone_and_the_median_play_time_leaving_out_ones_reached_before_recording()
 {
    let players = ["a", "b", "c", "d"];
    let rows = funnel(
        players.len(),
        &[
            m("a", "res1", 120.0, false),
            m("b", "res1", 240.0, false),
            m("c", "res1", 600.0, false),
            m("d", "res1", 10.0, true),
            m("a", "prime3", 480.0, false),
        ],
    );
    let res1 = rows.iter().find(|r| r.id == "res1").unwrap();
    assert_eq!(res1.reached, 4);
    assert_eq!(res1.share, 1.0);
    assert_eq!(res1.median_min, Some(4.0));
    assert_eq!(res1.target, "2–4 min");
    let p3 = rows.iter().find(|r| r.id == "prime3").unwrap();
    assert_eq!(p3.reached, 1);
    assert_eq!(p3.share, 0.25);
    assert_eq!(rows.iter().find(|r| r.id == "ended").unwrap().reached, 0);
    assert_eq!(rows.len(), PACING.len());
}

#[test]
fn ignores_records_that_are_not_milestones() {
    let bad = [
        MilestoneRow {
            player_id: "a".into(),
            data: Some("not json".into()),
            gt: 0.0,
            at: 0.0,
        },
        MilestoneRow {
            player_id: "a".into(),
            data: None,
            gt: 0.0,
            at: 0.0,
        },
        MilestoneRow {
            player_id: "a".into(),
            data: Some("{\"id\":7}".into()),
            gt: 0.0,
            at: 0.0,
        },
    ];
    assert!(funnel(1, &bad).iter().all(|r| r.reached == 0));
}
