import type { GameState } from './state';

/** Version counter per state; bumped whenever anything that feeds compilation changes. */
const versions = new WeakMap<GameState, number>();

export function invalidate(s: GameState): void {
  versions.set(s, (versions.get(s) ?? 0) + 1);
}

export function versionOf(s: GameState): number {
  return versions.get(s) ?? 0;
}
