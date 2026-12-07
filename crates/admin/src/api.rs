//! Shapes of the Worker's /api/admin/* responses (see worker/index.ts).

use serde::Deserialize;

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct PlayerRow {
    pub id: String,
    pub name: Option<String>,
    pub first_seen: f64,
    pub last_seen: f64,
    pub build: Option<String>,
    /// JSON text: {browser, mobile, w, h, dpr}.
    pub device: Option<String>,
    #[serde(default)]
    pub sessions: f64,
    /// JSON text: {play, night, age, codex}.
    #[serde(default)]
    pub last_metric: Option<String>,
    #[serde(default)]
    pub errors: f64,
    #[serde(default)]
    pub flags: f64,
    #[serde(default)]
    pub snapshots: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct MilestoneRow {
    pub player_id: String,
    pub data: Option<String>,
    pub gt: f64,
    pub at: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ErrorRow {
    pub player_id: String,
    pub name: Option<String>,
    pub data: Option<String>,
    pub at: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Overview {
    pub players: Vec<PlayerRow>,
    pub milestones: Vec<MilestoneRow>,
    pub errors: Vec<ErrorRow>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct SessionRow {
    pub id: String,
    pub started_at: f64,
    pub last_at: f64,
    pub build: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct SnapRow {
    pub id: String,
    pub session_id: String,
    pub at: f64,
    pub gt: f64,
    pub reason: Option<String>,
    pub night: Option<f64>,
    pub age: Option<f64>,
    pub play: Option<f64>,
    pub size: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct EventRow {
    pub id: String,
    pub session_id: String,
    pub kind: String,
    pub at: f64,
    pub gt: f64,
    pub data: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct MetricRow {
    pub at: f64,
    pub gt: f64,
    pub data: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct PlayerDetail {
    pub player: PlayerRow,
    pub sessions: Vec<SessionRow>,
    pub snapshots: Vec<SnapRow>,
    pub events: Vec<EventRow>,
    pub metrics: Vec<MetricRow>,
}

/// A snapshot with its save (GET /api/admin/snapshot/:id).
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct SnapshotFull {
    pub id: String,
    pub save: String,
    pub gt: f64,
    pub at: f64,
}

/// Parse a JSON text column; anything malformed reads as None.
pub fn parse<T: serde::de::DeserializeOwned>(s: Option<&str>) -> Option<T> {
    serde_json::from_str(s?).ok()
}
