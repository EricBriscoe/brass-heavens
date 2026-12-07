//! The Maker's journal: thirty pages, each unlocked by a trigger.

use crate::derived::{has, has_axiom, tempo};
use crate::jsmath;
use crate::resonance::{all_res, level_from_insight, resonances_at_limit};
use crate::state::GameState;

#[derive(Clone, Copy, Debug)]
pub struct Page {
    pub id: &'static str,
    /// Roman numeral shown on the page.
    pub n: &'static str,
    pub text: &'static str,
    pub hint: &'static str,
    pub when: fn(&GameState) -> bool,
}

fn found(s: &GameState, k: &str) -> bool {
    s.codex.get(k).is_some_and(|r| r.discovered)
}

fn found_count(s: &GameState) -> usize {
    all_res().iter().filter(|r| found(s, &r.key)).count()
}

fn owned(s: &GameState) -> usize {
    s.halls[0].spheres.iter().filter(|x| x.owned).count()
}

fn max_level(s: &GameState) -> f64 {
    let levels = s.codex.values().map(|r| {
        if r.discovered {
            level_from_insight(r.insight)
        } else {
            0.0
        }
    });
    jsmath::max_of(std::iter::once(0.0).chain(levels))
}

fn fastest(s: &GameState) -> f64 {
    let mut m = f64::INFINITY;
    for h in &s.halls {
        if h.owned {
            for x in &h.spheres {
                if x.owned && x.mounted {
                    m = jsmath::min(m, x.gears.iter().fold(1.0, |a, b| a * b));
                }
            }
        }
    }
    m
}

fn when_crank(s: &GameState) -> bool {
    s.stats.crank_clicks >= 1.0 || s.beat >= 1.0
}
fn when_spring(s: &GameState) -> bool {
    s.works.mainspring
}
fn when_octave(s: &GameState) -> bool {
    found(s, "2:1")
}
fn when_fifth(s: &GameState) -> bool {
    found(s, "3:2")
}
fn when_deep(s: &GameState) -> bool {
    s.works.depth >= 3.0
}
fn when_gc(s: &GameState) -> bool {
    s.stats.gcs >= 1.0 && owned(s) >= 3
}
fn when_lead(s: &GameState) -> bool {
    owned(s) >= 4
}
fn when_limit4(s: &GameState) -> bool {
    resonances_at_limit(4.0).iter().all(|r| found(s, &r.key))
}
fn when_dawnopen(s: &GameState) -> bool {
    s.flags.truthy("dawnOpen")
}
fn when_dawn(s: &GameState) -> bool {
    s.dawns >= 1.0
}
fn when_firm(s: &GameState) -> bool {
    !s.nodes.is_empty()
}
fn when_five(s: &GameState) -> bool {
    has(s, "g.fifth")
}
fn when_comet(s: &GameState) -> bool {
    s.stats.comets >= 1.0
}
fn when_mastery(s: &GameState) -> bool {
    max_level(s) >= 3.0
}
fn when_harm(s: &GameState) -> bool {
    has(s, "a.harm1")
}
fn when_seven(s: &GameState) -> bool {
    has(s, "g.seventh")
}
fn when_drone(s: &GameState) -> bool {
    tempo(s) / fastest(s) > 8.0
}
fn when_vigilgate(s: &GameState) -> bool {
    has(s, "a.vigil")
}
fn when_vigil(s: &GameState) -> bool {
    !s.vigils_done.is_empty()
}
fn when_stars10(s: &GameState) -> bool {
    s.stars.len() >= 10
}
fn when_res20(s: &GameState) -> bool {
    found_count(s) >= 20
}
fn when_pole(s: &GameState) -> bool {
    has(s, "a.pole")
}
fn when_precess(s: &GameState) -> bool {
    s.precessions >= 1.0
}
fn when_hall2(s: &GameState) -> bool {
    s.halls.iter().filter(|h| h.owned).count() >= 2
}
fn when_syzygy(s: &GameState) -> bool {
    s.stats.syzygies >= 1.0
}
fn when_eleven(s: &GameState) -> bool {
    has_axiom(s, "p11")
}
fn when_sixteen(s: &GameState) -> bool {
    has_axiom(s, "lim16")
}
fn when_halls4(s: &GameState) -> bool {
    s.halls.iter().all(|h| h.owned)
}
fn when_all79(s: &GameState) -> bool {
    found_count(s) >= all_res().len()
}
fn when_last(s: &GameState) -> bool {
    s.ended
}

pub const JOURNAL: &[Page] = &[
    Page {
        id: "crank",
        n: "I",
        text: "The crank still turns. That is more than I can say for the sky.",
        hint: "Each turn of the crank is one beat. Copper chimes every beat it completes an orbit.",
        when: when_crank,
    },
    Page {
        id: "spring",
        n: "II",
        text: "Wound the mainspring. It ticks on without me now, which is a relief to my wrist and an insult to my pride.",
        hint: "Lumen arrives on its own now. Tin is the next sphere worth buying.",
        when: when_spring,
    },
    Page {
        id: "octave",
        n: "III",
        text: "Two wheels, one twice the other. When they come round together the room rings. Write this down: it is not the wheels that matter. It is the together.",
        hint: "Spheres pay far more when they chime on the same beat. The Ephemeris shows when.",
        when: when_octave,
    },
    Page {
        id: "fifth",
        n: "IV",
        text: "Cut a wheel of three today. It quarrels with the twos. Then every sixth beat it agrees with them, and the agreement is sweeter than anything the twos said alone.",
        hint: "Periods 2, 3 and 6 make three resonances at once. Try it.",
        when: when_fifth,
    },
    Page {
        id: "deep",
        n: "V",
        text: "A deeper train. Three wheels to a sphere. The arithmetic is getting away from me, which I take as a sign it is working.",
        hint: "A period is the product of its gears: 2 × 2 × 3 is 12.",
        when: when_deep,
    },
    Page {
        id: "gc",
        n: "VI",
        text: "Everything struck at once and the lamp flared. I have named it the Grand Conjunction, because I am old enough to be allowed grand names.",
        hint: "Shorter common cycles mean more Grand Conjunctions. Longer ones mean brighter chords.",
        when: when_gc,
    },
    Page {
        id: "lead",
        n: "VII",
        text: "Lead is a slow, heavy metal and I trust it. Put it on the long period. Put the light things where they can run.",
        hint: "Heavy spheres earn most on long periods; quick spheres on short ones.",
        when: when_lead,
    },
    Page {
        id: "limit4",
        n: "VIII",
        text: "Every pairing the four-limit allows has sounded. The machine knows all the words I have taught it. Now it must learn to say them louder.",
        hint: "Mass, tempo and mastery carry you now. The brightest chord is what the Dawn will measure.",
        when: when_limit4,
    },
    Page {
        id: "dawnopen",
        n: "IX",
        text: "Six spheres, and a chord bright enough to see by. I could stop here. I could wind it all back and start again with what I know.",
        hint: "Taking the Dawn resets the Night but keeps Starlight, which buys permanent stars.",
        when: when_dawnopen,
    },
    Page {
        id: "dawn",
        n: "X",
        text: "Morning. I struck the machine and let it run down. One star stayed in the window after sunrise. It was not there yesterday.",
        hint: "Spend Starlight on the Firmament. The Fifth Wheel opens the 5-gear.",
        when: when_dawn,
    },
    Page {
        id: "firm",
        n: "XI",
        text: "I have begun a chart of the stars that came back. They fall into figures, as stars do when you want them to.",
        hint: "Each constellation leads somewhere different. The Automaton saves you work; the Gearwright opens new wheels.",
        when: when_firm,
    },
    Page {
        id: "five",
        n: "XII",
        text: "Five is a stranger number than three. It makes a third that leans, like a door left open.",
        hint: "Limit 6 admits ratios like 5:4 and 6:5. A period of 60 sits well with 12, 15 and 20.",
        when: when_five,
    },
    Page {
        id: "comet",
        n: "XIII",
        text: "A comet crossed tonight and the machine happened to be in agreement with itself as it passed. The chord came back five times as bright. Happened to be. I will not leave that to chance again.",
        hint: "Watch the Ephemeris for comet windows. Engage so a Grand Conjunction lands inside one.",
        when: when_comet,
    },
    Page {
        id: "mastery",
        n: "XIV",
        text: "The Fifth sounds better than it did a month ago. The wheels have not changed. Something in the listening has.",
        hint: "Resonances level up as they sound, and each level adds strength. Old favourites are worth keeping.",
        when: when_mastery,
    },
    Page {
        id: "harm",
        n: "XV",
        text: "Built a small brass assistant to try tunings while I sleep. It is tireless and has no taste. Between us we manage.",
        hint: "The Harmonist proposes a full tuning. Ask for brightness before a Dawn, income otherwise.",
        when: when_harm,
    },
    Page {
        id: "seven",
        n: "XVI",
        text: "Seven does not belong to any scale I was taught. The seventh harmonic is flat to the ear and true to the wheel. I prefer the wheel.",
        hint: "Limit 8 brings 7:4, 7:6 and their kin. Periods built from 2, 3, 5 and 7 can hold a great many at once.",
        when: when_seven,
    },
    Page {
        id: "drone",
        n: "XVII",
        text: "Wind it fast enough and the ticking stops being ticking. I thought I was building a clock. It has been an instrument all along.",
        hint: "Turn the sound on if you have not. Fast spheres hold a tone instead of ringing.",
        when: when_drone,
    },
    Page {
        id: "vigilgate",
        n: "XVIII",
        text: "Some nights I play with one hand tied. It is foolish, and I learn more on those nights than on the others.",
        hint: "A Vigil is a Night under one rule. Reach its goal once and its reward is yours for good.",
        when: when_vigilgate,
    },
    Page {
        id: "vigil",
        n: "XIX",
        text: "Kept the vigil. The rule was a cage until the last hour, and then it was a key.",
        hint: "Vigil rewards survive every reset, Precession included.",
        when: when_vigil,
    },
    Page {
        id: "stars10",
        n: "XX",
        text: "Ten stars in the window. The neighbours have started to look up again. One asked me what I had done. I said I had been listening.",
        hint: "Each Dawn leaves a star for the chord you sounded. Hover over one to see it.",
        when: when_stars10,
    },
    Page {
        id: "res20",
        n: "XXI",
        text: "Twenty kinds of agreement now, and each with its own figure in the brass. I keep drawing them. I cannot help it.",
        hint: "The Codex shows each resonance’s figure. Unlit cells tell you how many remain.",
        when: when_res20,
    },
    Page {
        id: "pole",
        n: "XXII",
        text: "The whole sky wheels about one point, and the point itself moves, slowly, over an age. I had thought this a flaw. It is an invitation.",
        hint: "Precession resets the Firmament for Polestars. The Automaton stays with you.",
        when: when_pole,
    },
    Page {
        id: "precess",
        n: "XXIII",
        text: "Pulled the whole chart down and began it again. The stars I relit came quicker the second time. That is all experience is.",
        hint: "Polestars buy new Halls and Axioms. A second Hall changes everything.",
        when: when_precess,
    },
    Page {
        id: "hall2",
        n: "XXIV",
        text: "Built a second room and a second orrery in it. They share a mainspring, so they share a beat. They do not yet share a chord.",
        hint: "A Hall’s Grand Conjunction acts like a period. Halls at 360 and 240 meet every 720 beats.",
        when: when_hall2,
    },
    Page {
        id: "syzygy",
        n: "XXV",
        text: "Both rooms struck at once and the windows hummed in their frames. The chord took in every sphere in the house, and every pairing between them.",
        hint: "A Syzygy pays for every resonance across the Halls together. Pairs between Halls count too.",
        when: when_syzygy,
    },
    Page {
        id: "eleven",
        n: "XXVI",
        text: "Eleven. A wheel no clockmaker would cut. It sounds like a question.",
        hint: "Higher primes open stranger ratios. The Hall of Glass is a good home for odd periods.",
        when: when_eleven,
    },
    Page {
        id: "sixteen",
        n: "XXVII",
        text: "Opened the limit to sixteen. Seventy-nine possible agreements. I have written them all out on one page and pinned it above the bench.",
        hint: "The Codex score counts how many of the 79 your current drafts would sound together.",
        when: when_sixteen,
    },
    Page {
        id: "halls4",
        n: "XXVIII",
        text: "Four rooms. Brass, Glass, Jet and Gold. If I had known the house would need this many I would have bought a bigger house.",
        hint: "The simplest Great Chord is the harmonic series: periods in the proportion 1, 2, 3 … 16.",
        when: when_halls4,
    },
    Page {
        id: "all79",
        n: "XXIX",
        text: "Every agreement has sounded at least once, somewhere, at some hour. Never all together. My hands shake now when I cut the small wheels.",
        hint: "All 79 must ring in one Syzygy of all four Halls. The wait is long; the countdown is honest.",
        when: when_all79,
    },
    Page {
        id: "last",
        n: "Last",
        text: "One to sixteen, all at once. I never heard it. Whoever is reading this: it only ever needed someone to stay and listen.",
        hint: "The orrery runs on. Engrave a plate of the tuning that did it.",
        when: when_last,
    },
];

/// `PAGE_BY_ID.get(id)`.
pub fn page_by_id(id: &str) -> Option<&'static Page> {
    JOURNAL.iter().find(|p| p.id == id)
}
