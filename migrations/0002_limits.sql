-- Players who asked for their play to be deleted: later uploads for them are refused.
CREATE TABLE forgotten (
  player_id TEXT PRIMARY KEY,
  at INTEGER NOT NULL
);
-- Records and bytes accepted per UTC day, so no one can run up the database.
CREATE TABLE quota (
  day TEXT PRIMARY KEY,
  recs INTEGER NOT NULL,
  bytes INTEGER NOT NULL
);
-- The overview's per-player lookups by kind.
CREATE INDEX events_player_kind ON events(player_id, kind, at);
