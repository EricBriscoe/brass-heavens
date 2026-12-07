//! Geometry of the dashboard's line chart (LineChart.svelte).

use brass_admin::chart::{Chart, Mark, Pt};

fn pts() -> Vec<Pt> {
    vec![
        Pt { x: 0.0, y: 1.2 },
        Pt { x: 3.0, y: 2.5 },
        Pt { x: 8.5, y: 3.4 },
    ]
}

#[test]
fn scales_fit_the_data_with_whole_decades_on_the_y_axis() {
    let c = Chart::new(pts(), vec![], 600.0);
    assert_eq!((c.y_lo, c.y_hi), (1.0, 4.0));
    assert_eq!(c.y_ticks(), vec![1.0, 2.0, 3.0, 4.0]);
    assert_eq!(c.sx(0.0), 44.0);
    assert_eq!(c.sx(8.5), 600.0 - 64.0);
    assert_eq!(c.sy(4.0), 22.0);
}

#[test]
fn time_ticks_use_round_steps() {
    let c = Chart::new(pts(), vec![], 600.0);
    assert_eq!(c.x_ticks(), vec![0.0, 2.0, 4.0, 6.0, 8.0]);
    let long = Chart::new(
        vec![Pt { x: 0.0, y: 0.0 }, Pt { x: 500.0, y: 1.0 }],
        vec![],
        600.0,
    );
    assert_eq!(long.x_ticks(), vec![0.0, 120.0, 240.0, 360.0, 480.0]);
}

#[test]
fn the_path_is_written_to_a_tenth_of_a_pixel() {
    let c = Chart::new(
        vec![Pt { x: 0.0, y: 0.0 }, Pt { x: 1.0, y: 1.0 }],
        vec![],
        300.0,
    );
    assert_eq!(c.path(), "M44.0,164.0L236.0,22.0");
}

#[test]
fn milestone_labels_are_shown_only_where_there_is_room() {
    let marks = vec![
        Mark {
            x: 1.0,
            label: "a".into(),
        },
        Mark {
            x: 1.2,
            label: "b".into(),
        },
        Mark {
            x: 8.0,
            label: "c".into(),
        },
    ];
    let c = Chart::new(pts(), marks, 600.0);
    let shown: Vec<bool> = c.labelled().iter().map(|m| m.show).collect();
    assert_eq!(shown, [true, false, true]);
}

#[test]
fn the_crosshair_snaps_to_the_nearest_point() {
    let c = Chart::new(pts(), vec![], 600.0);
    assert_eq!(c.nearest(c.sx(2.6)), 1);
    assert_eq!(c.nearest(0.0), 0);
    assert_eq!(c.nearest(10_000.0), 2);
}

#[test]
fn an_empty_series_still_has_sane_scales() {
    let c = Chart::new(vec![], vec![], 600.0);
    assert_eq!((c.y_lo, c.y_hi), (0.0, 1.0));
    assert!(c.x_max > 0.0);
}
