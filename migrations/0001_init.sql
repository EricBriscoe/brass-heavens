-- Playtest analytics: players, sessions, events and save snapshots.
CREATE TABLE players (
  id TEXT PRIMARY KEY,
  name TEXT,
  first_seen INTEGER NOT NULL,
  last_seen INTEGER NOT NULL,
  build TEXT,
  device TEXT
);
CREATE TABLE sessions (
  id TEXT PRIMARY KEY,
  player_id TEXT NOT NULL,
  started_at INTEGER NOT NULL,
  last_at INTEGER NOT NULL,
  build TEXT,
  device TEXT
);
CREATE INDEX sessions_player ON sessions(player_id, started_at);
CREATE TABLE events (
  id TEXT PRIMARY KEY,
  player_id TEXT NOT NULL,
  session_id TEXT NOT NULL,
  kind TEXT NOT NULL,
  at INTEGER NOT NULL,
  gt REAL NOT NULL,
  data TEXT
);
CREATE INDEX events_player ON events(player_id, gt);
CREATE INDEX events_kind ON events(kind, at);
CREATE TABLE snapshots (
  id TEXT PRIMARY KEY,
  player_id TEXT NOT NULL,
  session_id TEXT NOT NULL,
  at INTEGER NOT NULL,
  gt REAL NOT NULL,
  reason TEXT,
  night INTEGER,
  age INTEGER,
  play REAL,
  size INTEGER,
  save TEXT NOT NULL
);
CREATE INDEX snapshots_player ON snapshots(player_id, gt);
