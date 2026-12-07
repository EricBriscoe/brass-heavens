//! Port of tests/actions.test.ts.

mod common;

use brass_engine::actions::{
    buy, buy_max, engage, set_draft_period, set_gear, toggle_mount, validate_draft,
};
use brass_engine::decimal::Decimal;
use brass_engine::derived::{
    BuyItem, cost_of, limit, mass_of, periods_available, primes_for, tempo,
};
use brass_engine::state::{GameState, new_game};
use common::close_to;

fn rich(mut s: GameState) -> GameState {
    s.lumen = Decimal::parse("1e30");
    s
}

const TIN: BuyItem = BuyItem::Sphere { hall: 0, sphere: 1 };

#[test]
fn new_game_starts_with_copper_mounted_at_period_1_and_nothing_else() {
    let s = new_game(1.0);
    assert!(s.lumen.is_zero());
    let copper = &s.halls[0].spheres[0];
    assert!(copper.owned && copper.mounted);
    assert_eq!(copper.gears, vec![1.0]);
    assert!(!s.halls[0].spheres[1].owned);
    assert!(!s.works.mainspring);
    assert_eq!(
        (s.works.escapement, s.works.depth, s.works.prime3),
        (0.0, 1.0, false)
    );
    assert_eq!(tempo(&s), 0.0);
    assert_eq!(limit(&s), 4.0);
    assert_eq!(primes_for(&s, 0), vec![2.0]);
}

#[test]
fn economy_matches_spec_section_7_costs() {
    let mut s = new_game(1.0);
    let c = |s: &GameState, it: BuyItem| cost_of(s, &it).to_number();
    assert_eq!(c(&s, BuyItem::Mainspring), 15.0);
    assert_eq!(c(&s, BuyItem::Escapement), 100.0);
    s.works.escapement = 1.0;
    assert_eq!(c(&s, BuyItem::Escapement), 400.0);
    assert_eq!(c(&s, TIN), 100.0);
    assert_eq!(c(&s, BuyItem::Sphere { hall: 0, sphere: 2 }), 8000.0);
    assert_eq!(c(&s, BuyItem::Sphere { hall: 0, sphere: 5 }), 2e10);
    assert_eq!(c(&s, BuyItem::Mass { hall: 0, sphere: 0 }), 10.0);
    assert_eq!(c(&s, BuyItem::Mass { hall: 0, sphere: 1 }), 20.0);
    s.halls[0].spheres[0].mass_level = 1.0;
    close_to(c(&s, BuyItem::Mass { hall: 0, sphere: 0 }), 12.0, 9);
    assert_eq!(c(&s, BuyItem::Depth), 4000.0);
    assert_eq!(c(&s, BuyItem::Prime3), 15000.0);
}

#[test]
fn economy_mass_doubles_every_25_levels() {
    let mut s = new_game(1.0);
    close_to(mass_of(&s, 0, 1), 3.0, 9);
    s.halls[0].spheres[1].mass_level = 24.0;
    close_to(mass_of(&s, 0, 1), 75.0, 9);
    s.halls[0].spheres[1].mass_level = 25.0;
    close_to(mass_of(&s, 0, 1), 156.0, 9);
}

#[test]
fn economy_tempo_is_1_2x_per_escapement_level_and_caps_at_24_levels() {
    let mut s = rich(new_game(1.0));
    assert!(buy(&mut s, &BuyItem::Mainspring));
    assert_eq!(tempo(&s), 1.0);
    buy(&mut s, &BuyItem::Escapement);
    buy(&mut s, &BuyItem::Escapement);
    close_to(tempo(&s), 1.44, 9);
    s.works.escapement = 24.0;
    assert!(!buy(&mut s, &BuyItem::Escapement));
}

#[test]
fn buying_fails_without_lumen_and_deducts_on_success() {
    let mut s = new_game(1.0);
    assert!(!buy(&mut s, &BuyItem::Mainspring));
    s.lumen = Decimal::from(20.0);
    assert!(buy(&mut s, &BuyItem::Mainspring));
    assert_eq!(s.lumen.to_number(), 5.0);
}

#[test]
fn buying_a_sphere_needs_a_free_period_iron_is_blocked_at_depth_1_until_depth_2() {
    let mut s = rich(new_game(1.0));
    assert!(buy(&mut s, &TIN));
    assert_eq!(periods_available(&s, 0), 2);
    let iron = BuyItem::Sphere { hall: 0, sphere: 2 };
    assert!(!buy(&mut s, &iron));
    buy(&mut s, &BuyItem::Depth);
    assert!(buy(&mut s, &iron));
}

#[test]
fn buying_a_bought_sphere_joins_the_draft_on_a_free_period_not_the_live_tuning() {
    let mut s = rich(new_game(1.0));
    buy(&mut s, &TIN);
    let tin = &s.halls[0].spheres[1];
    assert!(!tin.mounted);
    assert!(tin.draft_mounted);
    assert_eq!(tin.draft_gears, vec![2.0]);
}

#[test]
fn buying_buy_max_buys_as_many_mass_levels_as_affordable() {
    let mut s = new_game(1.0);
    s.lumen = Decimal::from(10.0 + 12.0 + 14.4 + 1.0);
    assert_eq!(buy_max(&mut s, &BuyItem::Mass { hall: 0, sphere: 0 }), 3.0);
    assert_eq!(s.halls[0].spheres[0].mass_level, 3.0);
    close_to(s.lumen.to_number(), 1.0, 6);
}

#[test]
fn draft_validate_draft_reports_a_shared_period() {
    let mut s = rich(new_game(1.0));
    buy(&mut s, &TIN);
    set_gear(&mut s, 0, 1, 0, 1.0);
    assert!(validate_draft(&s).join(" ").contains("share period 1"));
}

#[test]
fn draft_validate_draft_reports_a_locked_prime() {
    let mut s = rich(new_game(1.0));
    buy(&mut s, &TIN);
    set_gear(&mut s, 0, 1, 0, 3.0);
    assert!(validate_draft(&s).join(" ").contains("3-gear"));
}

#[test]
fn draft_validate_draft_reports_a_vigil_rule_break_silence_forbids_2_gears() {
    let mut s = rich(new_game(1.0));
    s.vigil = Some("silence".into());
    s.works.prime3 = true;
    buy(&mut s, &TIN);
    assert!(validate_draft(&s).join(" ").contains("Silence"));
    set_gear(&mut s, 0, 1, 0, 3.0);
    assert!(validate_draft(&s).is_empty());
}

#[test]
fn draft_engage_applies_the_draft_and_resets_the_beat() {
    let mut s = rich(new_game(1.0));
    buy(&mut s, &TIN);
    s.beat = 17.0;
    assert!(engage(&mut s));
    assert_eq!(s.beat, 0.0);
    assert!(s.halls[0].spheres[1].mounted);
    assert_eq!(s.halls[0].spheres[1].gears, vec![2.0]);
    assert_eq!(s.engages_this_night, 1.0);
}

#[test]
fn draft_engage_refuses_an_invalid_draft_and_leaves_state_alone() {
    let mut s = rich(new_game(1.0));
    buy(&mut s, &TIN);
    set_gear(&mut s, 0, 1, 0, 1.0);
    s.beat = 17.0;
    assert!(!engage(&mut s));
    assert_eq!(s.beat, 17.0);
}

#[test]
fn draft_set_draft_period_factors_the_period_into_gears() {
    let mut s = rich(new_game(1.0));
    s.works.depth = 3.0;
    s.works.prime3 = true;
    for sp in &mut s.halls[0].spheres {
        sp.gears = vec![1.0, 1.0, 1.0];
        sp.draft_gears = vec![1.0, 1.0, 1.0];
    }
    assert!(set_draft_period(&mut s, 0, 0, 12.0));
    assert_eq!(s.halls[0].spheres[0].draft_gears, vec![2.0, 2.0, 3.0]);
    assert!(!set_draft_period(&mut s, 0, 0, 16.0));
}

#[test]
fn draft_unmounting_in_the_draft_is_allowed_and_frees_the_period() {
    let mut s = rich(new_game(1.0));
    buy(&mut s, &TIN);
    toggle_mount(&mut s, 0, 0);
    assert!(!s.halls[0].spheres[0].draft_mounted);
    assert!(validate_draft(&s).is_empty());
}
