import { describe, it, expect } from 'vitest';
import Decimal from 'break_infinity.js';
import { newGame } from '../src/engine/state';
import { dawnGain, canDawn, dawn, buyNode, nodeCost, startVigil, polestarGain, canPrecess, precess, buyHall, buyAxiom, greatChordCoverage } from '../src/engine/prestige';
import { advanceBeats } from '../src/engine/advance';
import { afterSegment } from '../src/engine/milestones';
import { NODES } from '../src/engine/content/firmament';
import { tuned } from './helpers';

describe('Dawn', () => {
  it('Starlight formula: floor(3 * (BC / 1e7)^0.1)', () => {
    const s = newGame(1);
    s.brightest = 9;
    expect(dawnGain(s)).toBe(4);
    s.brightest = 27;
    expect(dawnGain(s)).toBe(300);
    s.brightest = 37;
    expect(dawnGain(s)).toBe(3000);
    s.vigilsDone.long = true;
    s.brightest = 26;
    expect(dawnGain(s)).toBe(300);
    s.brightest = -Infinity;
    expect(dawnGain(s)).toBe(0);
  });

  it('is closed until the first six-sphere grand conjunction reaches 1e9', () => {
    const s = newGame(1);
    s.brightest = 12;
    expect(canDawn(s)).toBe(false);
    s.flags.dawnOpen = true;
    expect(canDawn(s)).toBe(true);
  });

  it('resets the Night and keeps Codex, Starlight and the journal', () => {
    const s = tuned([2, 3, 6, 4]);
    s.flags.dawnOpen = true;
    s.brightest = 9.5;
    s.lumen = new Decimal('1e12');
    s.halls[0].spheres[0].massLevel = 50;
    s.works.escapement = 10;
    s.codex['3:2'] = { insight: 5000, discovered: true };
    s.journal['i'] = 1;
    const gain = dawnGain(s);
    dawn(s);
    expect(s.lumen.eq(0)).toBe(true);
    expect(s.halls[0].spheres.filter((x) => x.owned).length).toBe(1);
    expect(s.halls[0].spheres[0]).toMatchObject({ massLevel: 0, mounted: true, gears: [1] });
    expect(s.works).toMatchObject({ escapement: 0, depth: 1, prime3: false, mainspring: true });
    expect(s.codex['3:2'].insight).toBe(5000);
    expect(s.journal['i']).toBe(1);
    expect(s.starlight).toBe(gain);
    expect(s.starlightTotal).toBe(gain);
    expect(s.night).toBe(2);
    expect(s.dawns).toBe(1);
    expect(s.brightest).toBe(-Infinity);
    expect(s.stars.length).toBe(gain);
  });

  it('Head Start mounts spheres at the start of the next Night', () => {
    const s = newGame(1);
    s.flags.dawnOpen = true;
    s.nodes['f.heavy1'] = s.nodes['f.head1'] = s.nodes['f.head2'] = true;
    dawn(s);
    expect(s.halls[0].spheres.filter((x) => x.owned && x.mounted).length).toBe(5);
    expect(s.works.depth).toBe(3);
  });
});

describe('Firmament', () => {
  it('buyNode needs Starlight and the prerequisite', () => {
    const s = newGame(1);
    s.starlight = 1;
    expect(buyNode(s, 'g.fifth')).toBe(false);
    expect(buyNode(s, 'g.third')).toBe(true);
    expect(s.starlight).toBe(0);
    expect(buyNode(s, 'g.fifth')).toBe(false);
    s.starlight = 2;
    expect(buyNode(s, 'g.fifth')).toBe(true);
  });
  it('Stellar Cartography makes stars 25% cheaper (rounded up)', () => {
    const s = newGame(1);
    expect(nodeCost(s, 'l.octonary')).toBe(25);
    s.axioms.cartography = true;
    expect(nodeCost(s, 'l.octonary')).toBe(19);
  });
  it('The Pole needs 25 other stars lit', () => {
    const s = newGame(1);
    s.starlight = 1e6;
    for (const id of ['a.harm1', 'a.harm2', 'a.harm3']) s.nodes[id] = true;
    expect(buyNode(s, 'a.pole')).toBe(false);
    for (const n of NODES.slice(0, 25)) s.nodes[n.id] = true;
    expect(buyNode(s, 'a.pole')).toBe(true);
  });
});

describe('Vigils', () => {
  it('starting a Vigil takes the Dawn and applies the rule', () => {
    const s = newGame(1);
    s.flags.dawnOpen = true;
    s.nodes['a.vigil'] = true;
    s.brightest = 9;
    expect(startVigil(s, 'three')).toBe(true);
    expect(s.vigil).toBe('three');
    expect(s.night).toBe(2);
    expect(s.starlight).toBe(4);
  });
  it('grants the reward once when the goal is reached', () => {
    const s = newGame(1);
    s.vigil = 'three';
    s.vigilBest = 8.2; // brightest chord sounded while the rule was kept
    afterSegment(s);
    afterSegment(s);
    expect(s.vigilsDone.three).toBe(true);
    expect(s.events.filter((e) => e.t === 'vigil').length).toBe(1);
  });
});

describe('Precession', () => {
  it('Polestars come from the brightest chord of the Age', () => {
    const s = newGame(1);
    s.brightestAge = 40;
    expect(polestarGain(s)).toBe(8);
    s.brightestAge = 20;
    expect(polestarGain(s)).toBe(0);
  });
  it('needs The Pole', () => {
    const s = newGame(1);
    s.brightestAge = 40;
    expect(canPrecess(s)).toBe(false);
    s.nodes['a.pole'] = true;
    expect(canPrecess(s)).toBe(true);
  });
  it('keeps Automaton stars, Codex and Vigil rewards; resets Starlight and other stars', () => {
    const s = newGame(1);
    s.nodes = { 'a.pole': true, 'a.apprentice': true, 'g.third': true, 'l.senarius': true };
    s.brightestAge = 40;
    s.starlight = 300;
    s.starlightAge = 900;
    s.codex['2:1'] = { insight: 10, discovered: true };
    s.vigilsDone.fog = true;
    s.flags.dawnOpen = true;
    precess(s);
    expect(s.nodes).toEqual({ 'a.pole': true, 'a.apprentice': true });
    expect(s.starlight).toBe(0);
    expect(s.polestars).toBe(8);
    expect(s.age).toBe(2);
    expect(s.codex['2:1'].insight).toBe(10);
    expect(s.vigilsDone.fog).toBe(true);
    expect(s.brightestAge).toBe(-Infinity);
    expect(s.bestAgeStarlight).toBe(900);
  });
  it('Memory of Light starts the Age with 10% of the best Age', () => {
    const s = newGame(1);
    s.nodes['a.pole'] = true;
    s.axioms.memory = true;
    s.brightestAge = 40;
    s.starlightAge = 1500;
    precess(s);
    expect(s.starlight).toBe(150);
  });
  it('Halls and Axioms cost Polestars', () => {
    const s = newGame(1);
    s.polestars = 3;
    expect(buyHall(s, 2)).toBe(false);
    expect(buyHall(s, 1)).toBe(true);
    expect(s.halls[1].owned).toBe(true);
    expect(s.polestars).toBe(0);
    s.polestars = 4;
    expect(buyAxiom(s, 'p11')).toBe(true);
    expect(s.axioms.p11).toBe(true);
  });
});

describe('the Great Chord', () => {
  it('the harmonic series across four Halls ends the game', () => {
    const s = newGame(1);
    s.axioms = { p11: true, p13: true, lim12: true, lim16: true };
    for (const h of s.halls) h.owned = true;
    tuned([2, 4, 6, 8, 10, 12, 14, 16], { s, hall: 0 });
    tuned([1, 3, 5, 7, 9, 11, 13, 15], { s, hall: 1 });
    tuned([1, 2], { s, hall: 2 });
    tuned([1, 3], { s, hall: 3 });
    s.beat = 0;
    expect(greatChordCoverage(s).covered.size).toBe(79);
    advanceBeats(s, 720719);
    expect(s.ended).toBe(false);
    advanceBeats(s, 1);
    expect(s.ended).toBe(true);
    expect(s.events.some((e) => e.t === 'ended')).toBe(true);
  });
});
