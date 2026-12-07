import { SANDBOX_KEY } from '../app/sandboxKey';

/** Open a save in a non-saving, non-recording copy of the game in a new tab. */
export function openSandbox(save: string): void {
  localStorage.setItem(SANDBOX_KEY, save);
  window.open('/?sandbox', '_blank');
}
