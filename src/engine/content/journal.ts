import type { GameState } from '../state';
import { tempo } from '../derived';
import { ALL_RES, resonancesAtLimit, levelFromInsight } from '../resonance';

export interface Page {
  id: string;
  /** Roman numeral shown on the page. */
  n: string;
  text: string;
  hint: string;
  when: (s: GameState) => boolean;
}

const found = (s: GameState, k: string) => !!s.codex[k]?.discovered;
const foundCount = (s: GameState) => ALL_RES.reduce((n, r) => n + (found(s, r.key) ? 1 : 0), 0);
const owned = (s: GameState, h = 0) => s.halls[h].spheres.filter((x) => x.owned).length;
const maxLevel = (s: GameState) => Math.max(0, ...Object.values(s.codex).map((r) => (r.discovered ? levelFromInsight(r.insight) : 0)));
const fastest = (s: GameState) => {
  let m = Infinity;
  for (const h of s.halls) if (h.owned) for (const x of h.spheres) if (x.owned && x.mounted) m = Math.min(m, x.gears.reduce((a, b) => a * b, 1));
  return m;
};

export const JOURNAL: Page[] = [
  { id: 'crank', n: 'I', text: 'The crank still turns. That is more than I can say for the sky.', hint: 'Each turn of the crank is one beat. Copper chimes every beat it completes an orbit.', when: (s) => s.stats.crankClicks >= 1 || s.beat >= 1 },
  { id: 'spring', n: 'II', text: 'Wound the mainspring. It ticks on without me now, which is a relief to my wrist and an insult to my pride.', hint: 'Lumen arrives on its own now. Tin is the next sphere worth buying.', when: (s) => s.works.mainspring },
  { id: 'octave', n: 'III', text: 'Two wheels, one twice the other. When they come round together the room rings. Write this down: it is not the wheels that matter. It is the together.', hint: 'Spheres pay far more when they chime on the same beat. The Ephemeris shows when.', when: (s) => found(s, '2:1') },
  { id: 'fifth', n: 'IV', text: 'Cut a wheel of three today. It quarrels with the twos. Then every sixth beat it agrees with them, and the agreement is sweeter than anything the twos said alone.', hint: 'Periods 2, 3 and 6 make three resonances at once. Try it.', when: (s) => found(s, '3:2') },
  { id: 'deep', n: 'V', text: 'A deeper train. Three wheels to a sphere. The arithmetic is getting away from me, which I take as a sign it is working.', hint: 'A period is the product of its gears: 2 × 2 × 3 is 12.', when: (s) => s.works.depth >= 3 },
  { id: 'gc', n: 'VI', text: 'Everything struck at once and the lamp flared. I have named it the Grand Conjunction, because I am old enough to be allowed grand names.', hint: 'Shorter common cycles mean more Grand Conjunctions. Longer ones mean brighter chords.', when: (s) => s.stats.gcs >= 1 && owned(s) >= 3 },
  { id: 'lead', n: 'VII', text: 'Lead is a slow, heavy metal and I trust it. Put it on the long period. Put the light things where they can run.', hint: 'Heavy spheres earn most on long periods; quick spheres on short ones.', when: (s) => owned(s) >= 4 },
  { id: 'limit4', n: 'VIII', text: 'Every pairing the four-limit allows has sounded. The machine knows all the words I have taught it. Now it must learn to say them louder.', hint: 'Mass, tempo and mastery carry you now. The brightest chord is what the Dawn will measure.', when: (s) => resonancesAtLimit(4).every((r) => found(s, r.key)) },
  { id: 'dawnopen', n: 'IX', text: 'Six spheres, and a chord bright enough to see by. I could stop here. I could wind it all back and start again with what I know.', hint: 'Taking the Dawn resets the Night but keeps Starlight, which buys permanent stars.', when: (s) => !!s.flags.dawnOpen },
  { id: 'dawn', n: 'X', text: 'Morning. I struck the machine and let it run down. One star stayed in the window after sunrise. It was not there yesterday.', hint: 'Spend Starlight on the Firmament. The Fifth Wheel opens the 5-gear.', when: (s) => s.dawns >= 1 },
  { id: 'firm', n: 'XI', text: 'I have begun a chart of the stars that came back. They fall into figures, as stars do when you want them to.', hint: 'Each constellation leads somewhere different. The Automaton saves you work; the Gearwright opens new wheels.', when: (s) => Object.keys(s.nodes).length >= 1 },
  { id: 'five', n: 'XII', text: 'Five is a stranger number than three. It makes a third that leans, like a door left open.', hint: 'Limit 6 admits ratios like 5:4 and 6:5. A period of 60 sits well with 12, 15 and 20.', when: (s) => !!s.nodes['g.fifth'] },
  { id: 'comet', n: 'XIII', text: 'A comet crossed tonight and the machine happened to be in agreement with itself as it passed. The chord came back five times as bright. Happened to be. I will not leave that to chance again.', hint: 'Watch the Ephemeris for comet windows. Engage so a Grand Conjunction lands inside one.', when: (s) => s.stats.comets >= 1 },
  { id: 'mastery', n: 'XIV', text: 'The Fifth sounds better than it did a month ago. The wheels have not changed. Something in the listening has.', hint: 'Resonances level up as they sound, and each level adds strength. Old favourites are worth keeping.', when: (s) => maxLevel(s) >= 3 },
  { id: 'harm', n: 'XV', text: 'Built a small brass assistant to try tunings while I sleep. It is tireless and has no taste. Between us we manage.', hint: 'The Harmonist proposes a full tuning. Ask for brightness before a Dawn, income otherwise.', when: (s) => !!s.nodes['a.harm1'] },
  { id: 'seven', n: 'XVI', text: 'Seven does not belong to any scale I was taught. The seventh harmonic is flat to the ear and true to the wheel. I prefer the wheel.', hint: 'Limit 8 brings 7:4, 7:6 and their kin. Periods built from 2, 3, 5 and 7 can hold a great many at once.', when: (s) => !!s.nodes['g.seventh'] },
  { id: 'drone', n: 'XVII', text: 'Wind it fast enough and the ticking stops being ticking. I thought I was building a clock. It has been an instrument all along.', hint: 'Turn the sound on if you have not. Fast spheres hold a tone instead of ringing.', when: (s) => tempo(s) / fastest(s) > 8 },
  { id: 'vigilgate', n: 'XVIII', text: 'Some nights I play with one hand tied. It is foolish, and I learn more on those nights than on the others.', hint: 'A Vigil is a Night under one rule. Reach its goal once and its reward is yours for good.', when: (s) => !!s.nodes['a.vigil'] },
  { id: 'vigil', n: 'XIX', text: 'Kept the vigil. The rule was a cage until the last hour, and then it was a key.', hint: 'Vigil rewards survive every reset, Precession included.', when: (s) => Object.keys(s.vigilsDone).length >= 1 },
  { id: 'stars10', n: 'XX', text: 'Ten stars in the window. The neighbours have started to look up again. One asked me what I had done. I said I had been listening.', hint: 'Each Dawn leaves a star for the chord you sounded. Hover over one to see it.', when: (s) => s.stars.length >= 10 },
  { id: 'res20', n: 'XXI', text: 'Twenty kinds of agreement now, and each with its own figure in the brass. I keep drawing them. I cannot help it.', hint: 'The Codex shows each resonance’s figure. Unlit cells tell you how many remain.', when: (s) => foundCount(s) >= 20 },
  { id: 'pole', n: 'XXII', text: 'The whole sky wheels about one point, and the point itself moves, slowly, over an age. I had thought this a flaw. It is an invitation.', hint: 'Precession resets the Firmament for Polestars. The Automaton stays with you.', when: (s) => !!s.nodes['a.pole'] },
  { id: 'precess', n: 'XXIII', text: 'Pulled the whole chart down and began it again. The stars I relit came quicker the second time. That is all experience is.', hint: 'Polestars buy new Halls and Axioms. A second Hall changes everything.', when: (s) => s.precessions >= 1 },
  { id: 'hall2', n: 'XXIV', text: 'Built a second room and a second orrery in it. They share a mainspring, so they share a beat. They do not yet share a chord.', hint: 'A Hall’s Grand Conjunction acts like a period. Halls at 360 and 240 meet every 720 beats.', when: (s) => s.halls.filter((h) => h.owned).length >= 2 },
  { id: 'syzygy', n: 'XXV', text: 'Both rooms struck at once and the windows hummed in their frames. The chord took in every sphere in the house, and every pairing between them.', hint: 'A Syzygy pays for every resonance across the Halls together. Pairs between Halls count too.', when: (s) => s.stats.syzygies >= 1 },
  { id: 'eleven', n: 'XXVI', text: 'Eleven. A wheel no clockmaker would cut. It sounds like a question.', hint: 'Higher primes open stranger ratios. The Hall of Glass is a good home for odd periods.', when: (s) => !!s.axioms.p11 },
  { id: 'sixteen', n: 'XXVII', text: 'Opened the limit to sixteen. Seventy-nine possible agreements. I have written them all out on one page and pinned it above the bench.', hint: 'The Codex score counts how many of the 79 your current drafts would sound together.', when: (s) => !!s.axioms.lim16 },
  { id: 'halls4', n: 'XXVIII', text: 'Four rooms. Brass, Glass, Jet and Gold. If I had known the house would need this many I would have bought a bigger house.', hint: 'The simplest Great Chord is the harmonic series: periods in the proportion 1, 2, 3 … 16.', when: (s) => s.halls.every((h) => h.owned) },
  { id: 'all79', n: 'XXIX', text: 'Every agreement has sounded at least once, somewhere, at some hour. Never all together. My hands shake now when I cut the small wheels.', hint: 'All 79 must ring in one Syzygy of all four Halls. The wait is long; the countdown is honest.', when: (s) => foundCount(s) >= ALL_RES.length },
  { id: 'last', n: 'Last', text: 'One to sixteen, all at once. I never heard it. Whoever is reading this: it only ever needed someone to stay and listen.', hint: 'The orrery runs on. Engrave a plate of the tuning that did it.', when: (s) => s.ended },
];

export const PAGE_BY_ID = new Map(JOURNAL.map((p) => [p.id, p]));
