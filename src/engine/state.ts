import Decimal from 'break_infinity.js';
import { SPHERES } from './content/spheres';
import { HALLS } from './content/halls';

export const SAVE_VERSION = 1;

export interface SphereSlot {
  owned: boolean;
  massLevel: number;
  /** Live tuning. Gear values are primes, 1 = empty slot. Period = product. */
  mounted: boolean;
  gears: number[];
  /** Workbench draft. */
  draftMounted: boolean;
  draftGears: number[];
}

export interface HallState {
  owned: boolean;
  spheres: SphereSlot[];
}

export interface ResState { insight: number; discovered: boolean }

export interface Star { night: number; logBright: number; periods: number[]; x: number; y: number; mag: number }

export type Notation = 'scientific' | 'engineering' | 'named';

export interface Settings {
  notation: Notation;
  volume: number;
  muted: boolean;
  soundPrompted: boolean;
  reducedMotion: 'system' | 'on' | 'off';
  textScale: number;
  offline: boolean;
}

export interface AutoSettings {
  mass: boolean;
  works: boolean;
  harmonist: boolean;
  harmonistGoal: 'income' | 'bright';
  cometCatch: boolean;
  dawn: boolean;
  dawnMinStarlight: number;
}

export interface Stats {
  beats: number;
  gcs: number;
  syzygies: number;
  comets: number;
  crankClicks: number;
  playSeconds: number;
  lumenTotal: Decimal;
}

export type GameEvent =
  | { t: 'discover'; key: string }
  | { t: 'level'; key: string; level: number }
  | { t: 'gc'; hall: number; log: number }
  | { t: 'syzygy'; halls: number; log: number }
  | { t: 'comet'; caught: boolean }
  | { t: 'journal'; id: string }
  | { t: 'vigil'; id: string }
  | { t: 'dawnOpen' }
  | { t: 'ended' };

export interface GameState {
  version: number;
  seed: number;
  lumen: Decimal;
  lumenNight: Decimal;

  /** Total simulated seconds ever; drives comets. */
  clock: number;
  nightTime: number;
  /** Beat within the current Epoch. */
  beat: number;
  beatFrac: number;
  /** Beats the crank has run ahead of the spring. */
  crankLead: number;

  works: { mainspring: boolean; escapement: number; depth: number; prime3: boolean };
  halls: HallState[];
  queuedEngage: boolean;
  engagesThisNight: number;

  night: number;
  /** log10 of the Brightest Chord this Night / this Age / ever. */
  brightest: number;
  /** Brightest chord this Night sounded while the live tuning kept the Vigil's rule. */
  vigilBest: number;
  brightestAge: number;
  brightestEver: number;

  codex: Record<string, ResState>;

  starlight: number;
  starlightAge: number;
  starlightTotal: number;
  bestAgeStarlight: number;
  nodes: Record<string, true>;
  stars: Star[];
  dawns: number;

  vigil: string | null;
  vigilsDone: Record<string, true>;

  age: number;
  polestars: number;
  polestarsTotal: number;
  axioms: Record<string, true>;
  precessions: number;

  auto: AutoSettings;
  /** Index of the next comet and the clock time its window opens (-1 = not scheduled). */
  cometIndex: number;
  cometAt: number;
  /** A Grand Conjunction has landed in the current comet window. */
  cometHit: boolean;

  journal: Record<string, number>;
  journalSeen: number;
  flags: Record<string, true>;

  stats: Stats;
  ended: boolean;
  settings: Settings;
  /** Real wall-clock ms at last save; set by the app, never read by the engine. */
  savedAt: number;

  /** Transient, not saved. */
  events: GameEvent[];
}

export function emptySphere(depth: number): SphereSlot {
  const g = Array(depth).fill(1);
  return { owned: false, massLevel: 0, mounted: false, gears: g.slice(), draftMounted: false, draftGears: g.slice() };
}

export function newHalls(depth: number): HallState[] {
  return HALLS.map((_, h) => ({ owned: h === 0, spheres: SPHERES.map(() => emptySphere(depth)) }));
}

export function newGame(seed: number): GameState {
  const s: GameState = {
    version: SAVE_VERSION,
    seed: seed >>> 0,
    lumen: new Decimal(0),
    lumenNight: new Decimal(0),
    clock: 0,
    nightTime: 0,
    beat: 0,
    beatFrac: 0,
    crankLead: 0,
    works: { mainspring: false, escapement: 0, depth: 1, prime3: false },
    halls: newHalls(1),
    queuedEngage: false,
    engagesThisNight: 0,
    night: 1,
    brightest: -Infinity,
    vigilBest: -Infinity,
    brightestAge: -Infinity,
    brightestEver: -Infinity,
    codex: {},
    starlight: 0,
    starlightAge: 0,
    starlightTotal: 0,
    bestAgeStarlight: 0,
    nodes: {},
    stars: [],
    dawns: 0,
    vigil: null,
    vigilsDone: {},
    age: 1,
    polestars: 0,
    polestarsTotal: 0,
    axioms: {},
    precessions: 0,
    auto: { mass: true, works: true, harmonist: false, harmonistGoal: 'income', cometCatch: true, dawn: false, dawnMinStarlight: 10 },
    cometIndex: 0,
    cometAt: -1,
    cometHit: false,
    journal: {},
    journalSeen: 0,
    flags: {},
    stats: { beats: 0, gcs: 0, syzygies: 0, comets: 0, crankClicks: 0, playSeconds: 0, lumenTotal: new Decimal(0) },
    ended: false,
    settings: { notation: 'scientific', volume: 0.6, muted: true, soundPrompted: false, reducedMotion: 'system', textScale: 1, offline: true },
    savedAt: 0,
    events: [],
  };
  const copper = s.halls[0].spheres[0];
  copper.owned = copper.mounted = copper.draftMounted = true;
  return s;
}
