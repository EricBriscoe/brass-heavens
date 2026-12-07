//! Port of src/app/components/Stats.svelte.

use crate::format::{fmt, fmt_d, fmt_l, fmt_time};
use crate::game::Store;
use brass_engine::resonance::all_res;
use brass_engine::state::GameState;
use leptos::prelude::*;

type Stat = (&'static str, fn(&GameState) -> String);

const ROWS: [Stat; 12] = [
    ("Time with the orrery", |s| fmt_time(s.stats.play_seconds)),
    ("Beats", |s| fmt(s.stats.beats)),
    ("Grand Conjunctions", |s| fmt(s.stats.gcs)),
    ("Syzygies", |s| fmt(s.stats.syzygies)),
    ("Comets caught", |s| fmt(s.stats.comets)),
    ("Turns of the crank", |s| fmt(s.stats.crank_clicks)),
    ("Lumen, all time", |s| fmt_d(s.stats.lumen_total)),
    ("Brightest chord ever", |s| fmt_l(s.brightest_ever)),
    ("Resonances heard", |s| {
        let found = all_res()
            .iter()
            .filter(|r| s.codex.get(&r.key).is_some_and(|x| x.discovered))
            .count();
        format!("{found} of {}", all_res().len())
    }),
    ("Dawns", |s| fmt(s.dawns)),
    ("Precessions", |s| fmt(s.precessions)),
    ("Stars returned", |s| fmt(s.stars.len() as f64)),
];

#[component]
pub fn Stats() -> impl IntoView {
    let g = expect_context::<Store>();
    view! {
        <div class="panel stats-panel">
            <Show when=move || g.read(|s| s.ended)>
                <p class="light ended">"The Great Chord has sounded. The orrery runs on."</p>
            </Show>
            <table>
                <tbody>
                    {ROWS
                        .iter()
                        .map(|&(k, v)| {
                            view! {
                                <tr>
                                    <th scope="row">{k}</th>
                                    <td class="num">{move || g.read(v)}</td>
                                </tr>
                            }
                        })
                        .collect_view()}
                </tbody>
            </table>
        </div>
    }
}
