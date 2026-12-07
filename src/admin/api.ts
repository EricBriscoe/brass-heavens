const KEY = 'brass-heavens/admin-token';

export class Unauthorized extends Error {}

export function getToken(): string | null {
  return sessionStorage.getItem(KEY) ?? localStorage.getItem(KEY);
}

/** Kept for this tab only, unless the owner asks to be remembered on this device. */
export function setToken(token: string, remember: boolean): void {
  clearToken();
  (remember ? localStorage : sessionStorage).setItem(KEY, token);
}

export function clearToken(): void {
  sessionStorage.removeItem(KEY);
  localStorage.removeItem(KEY);
}

export async function api<T>(path: string, init: RequestInit = {}): Promise<T> {
  const r = await fetch(`/api/admin/${path}`, { ...init, headers: { authorization: `Bearer ${getToken() ?? ''}` }, cache: 'no-store' });
  if (r.status === 401) throw new Unauthorized('The token was refused.');
  if (!r.ok) throw new Error(`The server answered ${r.status} for ${path}.`);
  return r.json() as Promise<T>;
}

export interface PlayerRow {
  id: string;
  name: string | null;
  first_seen: number;
  last_seen: number;
  build: string | null;
  device: string | null;
  sessions: number;
  last_metric: string | null;
  errors: number;
  flags: number;
  snapshots: number;
}
export interface Overview {
  players: PlayerRow[];
  milestones: { player_id: string; data: string | null; gt: number; at: number }[];
  errors: { player_id: string; name: string | null; data: string | null; at: number }[];
}
export interface PlayerDetail {
  player: PlayerRow & { device: string | null };
  sessions: { id: string; started_at: number; last_at: number; build: string | null }[];
  snapshots: { id: string; session_id: string; at: number; gt: number; reason: string; night: number; age: number; play: number; size: number }[];
  events: { id: string; session_id: string; kind: string; at: number; gt: number; data: string | null }[];
  metrics: { at: number; gt: number; data: string | null }[];
}

export const parse = <T>(s: string | null | undefined): T | null => {
  try {
    return s ? (JSON.parse(s) as T) : null;
  } catch {
    return null;
  }
};
