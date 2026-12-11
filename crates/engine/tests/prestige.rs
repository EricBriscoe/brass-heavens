//! Port of tests/prestige.test.ts.

mod common;

use brass_engine::advance::{advance_beats, new_report};
use brass_engine::content::firmament::NODES;
use brass_engine::decimal::Decimal;
use brass_engine::derived::{log_global, rank_bonus, vigil_next_goal, vigil_rank};
use brass_engine::milestones::after_segment;
use brass_engine::prestige::{
    age_share, buy_axiom, buy_hall, buy_node, can_dawn, can_precess, cheapest_node, dawn,
    dawn_gain, great_chord_coverage, node_cost, polestar_gain, polestar_rate, precess,
    raise_zenith, start_vigil, zenith_blocker, zenith_cost,
};
use brass_engine::state::{GameEvent, Record, ResState, new_game};
use common::{Tuned, tuned, tuned_in};

#[test]
fn dawn_starlight_formula_floor_3_x_bc_over_1e7_pow_0_1() {
    let mut s = new_game(1.0);
    s.night_time = 900.0;
    s.brightest = 9.0;
    assert_eq!(dawn_gain(&s), 4.0);
    s.brightest = 27.0;
    assert_eq!(dawn_gain(&s), 300.0);
    s.brightest = 37.0;
    assert_eq!(dawn_gain(&s), 3000.0);
    s.vigils_done.set("long");
    s.brightest = 26.0;
    assert_eq!(dawn_gain(&s), 300.0);
    s.brightest = f64::NEG_INFINITY;
    assert_eq!(dawn_gain(&s), 0.0);
}

#[test]
fn a_night_pays_starlight_for_its_length_and_less_than_its_share_under_fifteen_minutes() {
    // The brightest chord sets a rate per 15 minutes. A shorter Night pays (length / 15 min)^2 of
    // it, so a Night of a few minutes pays almost nothing; a longer one pays for all of its time.
    let mut s = new_game(1.0);
    s.brightest = 27.0; // worth 300
    s.night_time = 0.0;
    assert_eq!(dawn_gain(&s), 0.0);
    s.night_time = 180.0;
    assert_eq!(dawn_gain(&s), 12.0);
    s.night_time = 450.0;
    assert_eq!(dawn_gain(&s), 75.0);
    s.night_time = 900.0;
    assert_eq!(dawn_gain(&s), 300.0);
    s.night_time = 1800.0;
    assert_eq!(dawn_gain(&s), 600.0);
    s.night_time = 4.0 * 3600.0;
    assert_eq!(dawn_gain(&s), 4800.0);
}

#[test]
fn dawn_is_closed_until_the_first_six_sphere_grand_conjunction_reaches_1e9() {
    let mut s = new_game(1.0);
    s.brightest = 12.0;
    assert!(!can_dawn(&s));
    s.flags.set("dawnOpen");
    assert!(can_dawn(&s));
}

#[test]
fn dawn_resets_the_night_and_keeps_codex_starlight_and_the_journal() {
    let mut s = tuned(&[2.0, 3.0, 6.0, 4.0]);
    s.flags.set("dawnOpen");
    s.brightest = 9.5;
    s.lumen = Decimal::parse("1e12");
    s.halls[0].spheres[0].mass_level = 50.0;
    s.works.escapement = 10.0;
    s.codex.insert(
        "3:2",
        ResState {
            insight: 5000.0,
            discovered: true,
        },
    );
    s.journal.insert("i", 1.0);
    let gain = dawn_gain(&s);
    dawn(&mut s, None);
    assert!(s.lumen.is_zero());
    assert_eq!(s.halls[0].spheres.iter().filter(|x| x.owned).count(), 1);
    let copper = &s.halls[0].spheres[0];
    assert_eq!((copper.mass_level, copper.mounted), (0.0, true));
    assert_eq!(copper.gears, vec![1.0]);
    assert_eq!(
        (
            s.works.escapement,
            s.works.depth,
            s.works.prime3,
            s.works.mainspring
        ),
        (0.0, 1.0, false, true)
    );
    assert_eq!(s.codex.get("3:2").unwrap().insight, 5000.0);
    assert_eq!(s.journal.get("i"), Some(&1.0));
    assert_eq!(s.starlight, gain);
    assert_eq!(s.starlight_total, gain);
    assert_eq!(s.night, 2.0);
    assert_eq!(s.dawns, 1.0);
    assert_eq!(s.brightest, f64::NEG_INFINITY);
    assert_eq!(s.stars.len() as f64, gain);
}

#[test]
fn dawn_head_start_mounts_spheres_at_the_start_of_the_next_night() {
    let mut s = new_game(1.0);
    s.flags.set("dawnOpen");
    for id in ["f.heavy1", "f.head1", "f.head2"] {
        s.nodes.set(id);
    }
    dawn(&mut s, None);
    assert_eq!(
        s.halls[0]
            .spheres
            .iter()
            .filter(|x| x.owned && x.mounted)
            .count(),
        5
    );
    assert_eq!(s.works.depth, 3.0);
}

#[test]
fn firmament_buy_node_needs_starlight_and_the_prerequisite() {
    let mut s = new_game(1.0);
    s.starlight = 1.0;
    assert!(!buy_node(&mut s, "g.fifth"));
    assert!(buy_node(&mut s, "g.third"));
    assert_eq!(s.starlight, 0.0);
    assert!(!buy_node(&mut s, "g.fifth"));
    s.starlight = 2.0;
    assert!(buy_node(&mut s, "g.fifth"));
}

#[test]
fn firmament_stellar_cartography_makes_stars_25_percent_cheaper_rounded_up() {
    let mut s = new_game(1.0);
    assert_eq!(node_cost(&s, "l.octonary"), 25.0);
    s.axioms.set("cartography");
    assert_eq!(node_cost(&s, "l.octonary"), 19.0);
}

#[test]
fn firmament_the_pole_needs_25_other_stars_lit() {
    let mut s = new_game(1.0);
    s.starlight = 1e6;
    for id in ["a.harm1", "a.harm2", "a.harm3"] {
        s.nodes.set(id);
    }
    assert!(!buy_node(&mut s, "a.pole"));
    for n in &NODES[..25] {
        s.nodes.set(n.id);
    }
    assert!(buy_node(&mut s, "a.pole"));
}

#[test]
fn vigils_starting_a_vigil_takes_the_dawn_and_applies_the_rule() {
    let mut s = new_game(1.0);
    s.flags.set("dawnOpen");
    s.nodes.set("a.vigil");
    s.brightest = 9.0;
    s.night_time = 900.0;
    assert!(start_vigil(&mut s, "three"));
    assert_eq!(s.vigil.as_deref(), Some("three"));
    assert_eq!(s.night, 2.0);
    assert_eq!(s.starlight, 4.0);
}

#[test]
fn vigils_grants_the_reward_once_when_the_goal_is_reached() {
    let mut s = new_game(1.0);
    s.vigil = Some("three".into());
    s.vigil_best = 8.2; // brightest chord sounded while the rule was kept
    after_segment(&mut s);
    after_segment(&mut s);
    assert!(s.vigils_done.truthy("three"));
    assert_eq!(
        s.events
            .iter()
            .filter(|e| matches!(e, GameEvent::Vigil { .. }))
            .count(),
        1
    );
}

#[test]
fn the_zenith_is_raised_with_starlight_and_makes_every_chord_brighter_outside_a_vigil() {
    let mut s = new_game(1.0);
    s.starlight = 1e6;
    // It opens with The Pole.
    assert_eq!(zenith_blocker(&s).as_deref(), Some("Needs The Pole"));
    assert!(!raise_zenith(&mut s));
    s.nodes.set("a.pole");
    let dark = log_global(&s);
    // Each level costs four times the last, from 2,000.
    assert_eq!(zenith_cost(&s), 2000.0);
    assert!(raise_zenith(&mut s));
    assert_eq!(
        (s.zenith, s.starlight, zenith_cost(&s)),
        (1.0, 998_000.0, 8000.0)
    );
    assert!(raise_zenith(&mut s));
    // Each level: every chord x1.5.
    assert!((log_global(&s) - dark - 2.0 * 1.5f64.log10()).abs() < 1e-9);
    // It is dark during a Vigil.
    s.vigil = Some("three".into());
    assert_eq!(log_global(&s), dark);
    s.vigil = None;
    // Not enough Starlight: nothing happens.
    s.starlight = 31_999.0;
    assert!(!raise_zenith(&mut s));
    assert_eq!(s.zenith, 2.0);
    // Stellar Cartography: the price grows x2 a level.
    s.axioms.set("cartography");
    assert_eq!(zenith_cost(&s), 8_000.0);
    // Precession puts it out.
    s.brightest_age = 40.0;
    s.age_time = 86400.0;
    assert!(precess(&mut s));
    assert_eq!(s.zenith, 0.0);
}

#[test]
fn an_age_earns_ten_times_the_polestars_for_every_thirty_orders_of_brightness() {
    let mut s = new_game(1.0);
    s.brightest_age = 40.0;
    assert_eq!(polestar_rate(&s), 8.0);
    s.brightest_age = 70.0;
    assert!((polestar_rate(&s) - 80.0).abs() < 1e-9);
    s.brightest_age = 100.0;
    assert!((polestar_rate(&s) - 800.0).abs() < 1e-6);
    // Nothing at or below 10^24.
    s.brightest_age = 24.0;
    assert_eq!(polestar_rate(&s), 0.0);
}

#[test]
fn deep_trains_the_long_count_and_the_late_halls_have_effects_that_count() {
    use brass_engine::derived::{gc_mult, log_mass};
    let mut s = new_game(1.0);
    // Each Deep Trains star: all mass x10.
    let bare = log_mass(&s, 0, 0);
    s.nodes.set("g.deep1");
    s.nodes.set("g.deep2");
    assert!((log_mass(&s, 0, 0) - bare - 2.0).abs() < 1e-12);
    // Heavy Metals III: all mass x100.
    s.nodes.set("f.heavy3");
    assert!((log_mass(&s, 0, 0) - bare - 4.0).abs() < 1e-12);
    // Gold: mass x10^20. Jet: its Grand Conjunction pays ten billion times over.
    assert!((log_mass(&s, 3, 0) - log_mass(&s, 0, 0) - 20.0).abs() < 1e-12);
    assert_eq!((gc_mult(2), gc_mult(0)), (Some(1e10), None));
    // The Long Count: the Zenith costs a quarter as much.
    s.vigils_done.set("long");
    assert_eq!(zenith_cost(&s), 500.0);
}

#[test]
fn with_the_comet_catcher_a_caught_comet_lights_the_rest_of_the_night() {
    use brass_engine::advance::{AdvanceOpts, advance_time};
    use brass_engine::derived::{comet_mult, log_global};
    use brass_engine::prestige::reset_night;
    let catch = |catcher: bool| {
        let mut s = new_game(1.0);
        s.nodes.set("e.comet");
        if catcher {
            s.nodes.set("a.comet");
        }
        // A comet window that has just closed on a caught comet.
        s.comet_at = s.clock;
        s.comet_hit = true;
        advance_time(&mut s, 10.0, AdvanceOpts::default());
        s
    };
    assert!(!catch(false).flags.truthy("cometNight"));
    let mut s = catch(true);
    assert!(s.flags.truthy("cometNight"));
    let lit = log_global(&s);
    // Longer Tails and Brighter Comets raise what it is worth: 5, then x10, then 100 for the 5.
    assert!((lit - comet_mult(&s).log10()).abs() < 1e-12 && comet_mult(&s) == 5.0);
    s.nodes.set("e.tails");
    s.nodes.set("e.bright");
    assert_eq!(comet_mult(&s), 1000.0);
    reset_night(&mut s);
    assert_eq!(log_global(&s), 0.0);
}

#[test]
fn auto_dawn_pays_ten_times_the_starlight_of_every_dawn() {
    let mut s = new_game(1.0);
    s.brightest = 40.0;
    let bare = brass_engine::prestige::dawn_rate(&s);
    s.nodes.set("a.dawn");
    assert_eq!(brass_engine::prestige::dawn_rate(&s), 10.0 * bare);
}

#[test]
fn vigils_kept_past_the_first_goal_gain_ranks() {
    // Three: goals 8, 13, 20, 24, 27.
    let mut s = new_game(1.0);
    s.vigil = Some("three".into());
    s.vigil_best = 13.5;
    after_segment(&mut s);
    assert!(s.vigils_done.truthy("three"));
    assert_eq!(vigil_rank(&s, "three"), 2.0);
    assert_eq!(vigil_next_goal(&s, "three"), Some(20.0));
    // Two ranks in one Night, announced once.
    s.events.clear();
    s.vigil_best = 25.0;
    after_segment(&mut s);
    after_segment(&mut s);
    assert_eq!(vigil_rank(&s, "three"), 4.0);
    assert_eq!(
        s.events
            .iter()
            .filter(|e| matches!(e, GameEvent::Vigil { .. }))
            .count(),
        1
    );
    s.vigil_best = 99.0;
    after_segment(&mut s);
    assert_eq!(vigil_rank(&s, "three"), 5.0);
    assert_eq!(vigil_next_goal(&s, "three"), None);
    // A Vigil kept before ranks existed is at rank 1; one never kept is at 0.
    let mut old = new_game(1.0);
    old.vigils_done.set("fog");
    assert_eq!(
        (vigil_rank(&old, "fog"), vigil_rank(&old, "lead")),
        (1.0, 0.0)
    );
    assert_eq!(vigil_next_goal(&old, "fog"), Some(43.0));
}

#[test]
fn each_vigil_rank_after_the_first_adds_four_percent_to_an_ages_polestars() {
    let mut s = new_game(1.0);
    s.age_time = 10.0 * 86400.0;
    s.brightest_age = 40.0; // 8 a day
    s.vigils_done.set("three");
    s.vigils_done.set("fog");
    assert_eq!((rank_bonus(&s), polestar_gain(&s)), (1.0, 80.0));
    s.vigil_ranks.insert("three", 4.0);
    s.vigil_ranks.insert("fog", 2.0);
    assert_eq!(rank_bonus(&s), 1.16);
    assert_eq!(polestar_gain(&s), 92.0);
}

#[test]
fn precession_polestars_come_from_the_brightest_chord_of_the_age() {
    let mut s = new_game(1.0);
    s.age_time = 86400.0;
    s.brightest_age = 40.0;
    assert_eq!(polestar_gain(&s), 8.0);
    s.brightest_age = 20.0;
    assert_eq!(polestar_gain(&s), 0.0);
}

#[test]
fn an_age_pays_polestars_for_each_day_it_lasts() {
    // ((40 - 24) / 4)^1.5 = 8 Polestars a day.
    let mut s = new_game(1.0);
    s.brightest_age = 40.0;
    assert_eq!(polestar_rate(&s), 8.0);
    assert_eq!(polestar_gain(&s), 0.0);
    s.age_time = 6.0 * 3600.0;
    assert_eq!((age_share(&s), polestar_gain(&s)), (0.25, 2.0));
    s.age_time = 3.5 * 86400.0;
    assert_eq!(polestar_gain(&s), 28.0);
    // An Age too short to have earned a Polestar cannot precess.
    s.nodes.set("a.pole");
    s.age_time = 3600.0;
    assert!(!can_precess(&s));
    s.age_time = 3.0 * 3600.0;
    assert!(can_precess(&s));
}

#[test]
fn the_age_clock_runs_with_the_machine_and_restarts_at_precession() {
    let mut s = tuned(&[2.0, 3.0]);
    s.works.mainspring = true;
    brass_engine::advance::advance_time(&mut s, 90.0, Default::default());
    assert_eq!(s.age_time, 90.0);
    s.nodes.set("a.pole");
    s.brightest_age = 40.0;
    s.age_time = 86400.0;
    assert!(precess(&mut s));
    assert_eq!(s.age_time, 0.0);
    assert_eq!(s.polestars, 8.0);
}

#[test]
fn precession_needs_the_pole() {
    let mut s = new_game(1.0);
    s.age_time = 86400.0;
    s.brightest_age = 40.0;
    assert!(!can_precess(&s));
    s.nodes.set("a.pole");
    assert!(can_precess(&s));
}

#[test]
fn precession_keeps_automaton_stars_codex_and_vigil_rewards_resets_starlight_and_other_stars() {
    let mut s = new_game(1.0);
    s.nodes = ["a.pole", "a.apprentice", "g.third", "l.senarius"]
        .into_iter()
        .map(|k| (k.to_string(), true))
        .collect();
    s.age_time = 86400.0;
    s.brightest_age = 40.0;
    s.starlight = 300.0;
    s.starlight_age = 900.0;
    s.codex.insert(
        "2:1",
        ResState {
            insight: 10.0,
            discovered: true,
        },
    );
    s.vigils_done.set("fog");
    s.flags.set("dawnOpen");
    precess(&mut s);
    let want: Record<bool> = ["a.pole", "a.apprentice"]
        .into_iter()
        .map(|k| (k.to_string(), true))
        .collect();
    // Same keys (TypeScript's toEqual ignores key order).
    assert_eq!(s.nodes.len(), want.len());
    assert!(want.keys().all(|k| s.nodes.truthy(k)));
    assert_eq!(s.starlight, 0.0);
    assert_eq!(s.polestars, 8.0);
    assert_eq!(s.age, 2.0);
    assert_eq!(s.codex.get("2:1").unwrap().insight, 10.0);
    assert!(s.vigils_done.truthy("fog"));
    assert_eq!(s.brightest_age, f64::NEG_INFINITY);
    assert_eq!(s.best_age_starlight, 900.0);
}

#[test]
fn precession_memory_of_light_starts_the_age_with_10_percent_of_the_best_age() {
    let mut s = new_game(1.0);
    s.nodes.set("a.pole");
    s.axioms.set("memory");
    s.age_time = 86400.0;
    s.brightest_age = 40.0;
    s.starlight_age = 1500.0;
    precess(&mut s);
    assert_eq!(s.starlight, 150.0);
}

#[test]
fn precession_halls_and_axioms_cost_polestars() {
    let mut s = new_game(1.0);
    s.polestars = 5.0;
    assert!(!buy_hall(&mut s, 2));
    assert!(buy_hall(&mut s, 1));
    assert!(s.halls[1].owned);
    assert_eq!(s.polestars, 0.0);
    s.polestars = 1299.0;
    assert!(!buy_axiom(&mut s, "p11"));
    s.polestars = 1300.0;
    assert!(buy_axiom(&mut s, "p11"));
    assert!(s.axioms.truthy("p11"));
}

#[test]
fn the_great_chord_the_harmonic_series_across_four_halls_ends_the_game() {
    let mut s = new_game(1.0);
    s.axioms = ["p11", "p13", "lim12", "lim16"]
        .into_iter()
        .map(|k| (k.to_string(), true))
        .collect();
    for h in &mut s.halls {
        h.owned = true;
    }
    let evens = [2.0, 4.0, 6.0, 8.0, 10.0, 12.0, 14.0, 16.0];
    let odds = [1.0, 3.0, 5.0, 7.0, 9.0, 11.0, 13.0, 15.0];
    tuned_in(
        &mut s,
        &evens,
        Tuned {
            hall: 0,
            ..Tuned::default()
        },
    );
    tuned_in(
        &mut s,
        &odds,
        Tuned {
            hall: 1,
            ..Tuned::default()
        },
    );
    tuned_in(
        &mut s,
        &[1.0, 2.0],
        Tuned {
            hall: 2,
            ..Tuned::default()
        },
    );
    tuned_in(
        &mut s,
        &[1.0, 3.0],
        Tuned {
            hall: 3,
            ..Tuned::default()
        },
    );
    s.beat = 0.0;
    assert_eq!(great_chord_coverage(&s, true).covered.len(), 79);
    advance_beats(&mut s, 720719.0, false, &mut new_report());
    assert!(!s.ended);
    // The chord sounds, but below 10^205 it does not end the game.
    advance_beats(&mut s, 1.0, false, &mut new_report());
    assert!(!s.ended);
    // Bright enough (here by the Zenith), it does.
    s.zenith = 1200.0;
    brass_engine::cache::invalidate(&mut s);
    s.beat = 720719.0;
    advance_beats(&mut s, 1.0, false, &mut new_report());
    assert!(s.ended);
    assert!(s.events.iter().any(|e| matches!(e, GameEvent::Ended)));
}

#[test]
fn buying_the_cheapest_star_repeatedly_lights_the_most_stars() {
    let mut s = new_game(1.0);
    s.starlight = 5.0;
    let mut bought = Vec::new();
    while let Some(id) = cheapest_node(&s) {
        assert!(buy_node(&mut s, id));
        bought.push(id);
    }
    // Third Wheel (1), then the 2s in table order: Fifth Wheel (needs the Third) and the first spring.
    assert_eq!(bought, ["g.third", "g.fifth", "e.spring1"]);
    assert_eq!(s.starlight, 0.0);
    assert_eq!(cheapest_node(&new_game(1.0)), None);
}
