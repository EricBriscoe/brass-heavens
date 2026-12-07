//! Port of tests/automation.test.ts.

mod common;

use brass_engine::advance::{AdvanceOpts, advance_time, catch_up};
use brass_engine::automation::{auto_buy, comet_catch};
use brass_engine::decimal::Decimal;
use brass_engine::jsmath::pow;
use brass_engine::state::{GameEvent, new_game};
use common::tuned;

#[test]
fn does_nothing_without_the_automaton_stars() {
    let mut s = new_game(1.0);
    s.works.mainspring = true;
    s.lumen = Decimal::from(1e6);
    auto_buy(&mut s);
    assert_eq!(s.lumen.to_number(), 1e6);
}

#[test]
fn apprentice_buys_mass_only_while_a_level_costs_at_most_a_quarter_of_the_lumen() {
    let mut s = new_game(1.0);
    s.nodes.set("a.apprentice");
    s.lumen = Decimal::from(100.0);
    auto_buy(&mut s);
    let lv = s.halls[0].spheres[0].mass_level;
    assert!(lv > 0.0);
    // the next level must cost more than 25% of what is left
    assert!(10.0 * pow(1.2, lv) > 0.25 * s.lumen.to_number());
}

#[test]
fn journeyman_buys_the_mainspring_spheres_and_depth_before_mass() {
    let mut s = new_game(1.0);
    s.nodes.set("a.apprentice");
    s.nodes.set("a.journeyman");
    s.lumen = Decimal::from(150.0);
    auto_buy(&mut s);
    assert!(s.works.mainspring);
    assert!(s.halls[0].spheres[1].owned);
}

#[test]
fn auto_buyers_run_during_offline_catch_up() {
    let mut s = tuned(&[1.0]);
    s.nodes.set("a.apprentice");
    catch_up(&mut s, 3600.0, Some(&mut auto_buy));
    assert!(s.halls[0].spheres[0].mass_level > 5.0);
}

#[test]
fn comet_catcher_re_engages_so_a_grand_conjunction_lands_inside_the_comet_window() {
    let mut s = tuned(&[8.0, 9.0]); // L = 72 beats at tempo 1: natural GCs at 72, 144...
    s.nodes.set("e.comet");
    s.nodes.set("a.comet");
    s.comet_at = 100.0; // window [100, 103): no natural GC there
    let mut caught = false;
    for _ in 0..1100 {
        comet_catch(&mut s);
        advance_time(&mut s, 0.1, AdvanceOpts::default());
        if s.events
            .iter()
            .any(|e| matches!(e, GameEvent::Comet { caught: true }))
        {
            caught = true;
        }
    }
    assert!(caught);
}

#[test]
fn comet_catcher_leaves_an_edited_draft_alone() {
    let mut s = tuned(&[8.0, 9.0]);
    s.nodes.set("e.comet");
    s.nodes.set("a.comet");
    s.comet_at = 100.0;
    s.halls[0].spheres[1].draft_gears = vec![3.0, 3.0, 3.0, 1.0, 1.0, 1.0];
    for _ in 0..1100 {
        comet_catch(&mut s);
        advance_time(&mut s, 0.1, AdvanceOpts::default());
    }
    assert_eq!(s.engages_this_night, 0.0);
}
