import { describe, it, expect } from 'vitest';
import { ratioPath } from '../src/render/rosette';
import { pitchFor, gcPitch, BELL_PARTIALS } from '../src/audio/audio';

describe('rosette icons', () => {
  it('draws one segment per sample, and different ratios draw different figures', () => {
    const p = ratioPath(3, 2, 48);
    expect(p.startsWith('M')).toBe(true);
    expect((p.match(/M/g) ?? []).length).toBe(36);
    expect(ratioPath(5, 4, 48)).not.toBe(p);
  });
});

describe('pitch and timbre', () => {
  it('puts the slowest sphere on A3, where small speakers carry it, and keeps period ratios as just intervals', () => {
    expect(pitchFor(12, 12)).toBe(220);
    expect(pitchFor(8, 12) / pitchFor(12, 12)).toBeCloseTo(1.5);
    expect(pitchFor(2, 6) / pitchFor(3, 6)).toBeCloseTo(1.5); // Copper on 2, Tin on 3: a pure fifth
  });
  it('folds everything into three octaves above A3', () => {
    for (const [p, slowest] of [[1, 720], [1, 7], [5, 13], [13, 13]]) {
      const f = pitchFor(p, slowest);
      expect(f).toBeGreaterThanOrEqual(220);
      expect(f).toBeLessThan(1760);
      expect(Math.log2((220 * slowest) / p / f) % 1).toBeCloseTo(0); // only whole octaves moved
    }
  });
  it('rings with harmonic overtones, so chords of just intervals line up instead of beating', () => {
    for (const [ratio] of BELL_PARTIALS) expect(Number.isInteger(ratio)).toBe(true);
    // Higher overtones are quieter and die sooner than the note itself.
    for (let k = 1; k < BELL_PARTIALS.length; k++) {
      expect(BELL_PARTIALS[k][1]).toBeLessThan(BELL_PARTIALS[k - 1][1]);
      expect(BELL_PARTIALS[k][2]).toBeLessThan(BELL_PARTIALS[k - 1][2]);
    }
  });
  it('sounds the Grand Conjunction an octave below the slowest sphere, not an inharmonic thud', () => {
    expect(gcPitch(12)).toBe(110);
    expect(Math.log2(pitchFor(12, 12) / gcPitch(12)) % 1).toBe(0);
  });
});
