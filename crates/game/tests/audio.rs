//! Tuning and scheduling of the orrery's chimes (src/audio/audio.ts; tests/render.test.ts).

use brass_game::audio::{
    AUDITION_CHORD_AFTER, AUDITION_GAP, BELL_PARTIALS, Cycle, Voice, audition_strikes, gc_pitch,
    pitch_for, schedule,
};

#[test]
fn tunes_the_slowest_sphere_to_a3_and_ratios_to_just_intervals() {
    assert_eq!(pitch_for(12.0, 12.0), 220.0);
    assert!((pitch_for(8.0, 12.0) / pitch_for(12.0, 12.0) - 1.5).abs() < 1e-9);
    assert!((pitch_for(2.0, 6.0) / pitch_for(3.0, 6.0) - 1.5).abs() < 1e-9);
}

#[test]
fn folds_everything_into_three_octaves_above_a3() {
    for (p, slowest) in [(1.0, 720.0), (1.0, 7.0), (5.0, 13.0), (13.0, 13.0)] {
        let f = pitch_for(p, slowest);
        assert!((220.0..1760.0).contains(&f), "{f}");
        let octaves: f64 = (220.0 * slowest / p / f).log2();
        assert!((octaves - octaves.round()).abs() < 1e-9);
    }
}

#[test]
fn rings_with_quieter_shorter_harmonic_overtones() {
    for (m, _, _) in BELL_PARTIALS {
        assert_eq!(m.fract(), 0.0);
    }
    for k in 1..BELL_PARTIALS.len() {
        assert!(BELL_PARTIALS[k].1 < BELL_PARTIALS[k - 1].1);
        assert!(BELL_PARTIALS[k].2 < BELL_PARTIALS[k - 1].2);
    }
}

#[test]
fn sounds_the_grand_conjunction_an_octave_below_the_slowest_sphere() {
    assert_eq!(gc_pitch(12.0), 110.0);
}

fn v(key: &str, p: f64) -> Voice {
    Voice { key: key.into(), p }
}

#[test]
fn spheres_chime_on_their_beats_and_a_chord_shares_one_loudness() {
    let all = [v("0:0", 2.0), v("0:1", 3.0)];
    let cycles = [Cycle { full_l: 6.0, n: 2 }];
    let s = schedule(&all, &cycles, 5.0, 6.0, 1.0 / 60.0, 1.0);
    assert!(s.drones.is_empty());
    // Beat 6: both spheres, a chord, plus the Grand Conjunction.
    let gains: Vec<f64> = s.bells.iter().map(|b| b.gain).collect();
    let each = 0.2 / 2f64.sqrt();
    assert_eq!(gains, [each, each, 0.2]);
    assert_eq!(s.bells[2].f, 110.0);
    assert_eq!(s.bells[2].decay, 3.0);
    assert!(s.bells.iter().all(|b| (b.at - 0.04).abs() < 1e-12));
}

#[test]
fn fast_spheres_drone_instead_of_chiming() {
    let all = [v("0:0", 1.0), v("0:1", 4.0)];
    let s = schedule(&all, &[], 0.0, 4.0, 0.1, 10.0);
    assert_eq!(s.drones.len(), 1);
    assert_eq!(s.drones[0].0, "0:0");
    assert!((s.drones[0].2 - 0.05).abs() < 1e-12);
    assert!(
        s.bells.iter().all(|b| b.f == pitch_for(4.0, 4.0)),
        "the drone does not also chime"
    );
    assert_eq!(s.bells.len(), 1);
    // Spread across the frame, at most 0.1 s.
    assert!((s.bells[0].at - (0.04 + 0.75 * 0.1)).abs() < 1e-12);
}

#[test]
fn a_long_jump_rings_nothing() {
    let all = [v("0:0", 2.0)];
    assert!(schedule(&all, &[], 0.0, 49.0, 1.0, 1.0).bells.is_empty());
    assert!(schedule(&all, &[], 0.0, 0.0, 1.0, 1.0).bells.is_empty());
}

#[test]
fn a_changed_period_leads_its_chord_and_the_others_sound_under_it() {
    let s = audition_strikes(&[2.0, 3.0, 6.0], Some(1), 0.0);
    assert_eq!(s.len(), 3);
    assert_eq!(s[0].f, pitch_for(3.0, 6.0));
    assert!(s.iter().all(|x| x.at == 0.0));
    assert!(s[0].gain > s[1].gain && s[1].gain == s[2].gain);
}

#[test]
fn listen_plays_the_draft_slowest_first_then_all_together() {
    let s = audition_strikes(&[2.0, 3.0, 6.0], None, 0.0);
    assert_eq!(s.len(), 6);
    let firsts: Vec<f64> = s[..3].iter().map(|x| x.f).collect();
    assert_eq!(
        firsts,
        [
            pitch_for(6.0, 6.0),
            pitch_for(3.0, 6.0),
            pitch_for(2.0, 6.0)
        ]
    );
    assert_eq!(s[1].at - s[0].at, AUDITION_GAP);
    assert!(
        s[3..]
            .iter()
            .all(|x| x.at == s[2].at + AUDITION_CHORD_AFTER)
    );
    assert!(audition_strikes(&[], None, 0.0).is_empty());
}

#[test]
fn an_audition_is_tuned_like_the_music_when_another_hall_plays_slower() {
    // Another Hall runs a period of 12, so the music is tuned to 12: the draft must be too.
    let s = audition_strikes(&[2.0, 3.0], Some(0), 12.0);
    assert_eq!(s[0].f, pitch_for(2.0, 12.0));
    assert_eq!(s[1].f, pitch_for(3.0, 12.0));
    // A slower draft than the rest of the music sets the key itself.
    assert_eq!(
        audition_strikes(&[2.0, 24.0], Some(0), 12.0)[0].f,
        pitch_for(2.0, 24.0)
    );
}
