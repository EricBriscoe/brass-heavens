//! The request handler of `worker/index.ts`, written against a [`Host`] (the Workers runtime in
//! production, a mock in tests) so every decision it makes runs natively under `cargo test`.
//!
//! Friends' games POST batched records to `/api/ingest`; the owner reads them through
//! `/api/admin/*` with a bearer token. Static files never reach the Worker (`run_worker_first`).

use std::future::Future;

use crate::js::{self, JsStr, Json, Throw};
use crate::schema::{self, Batch, MAX_BODY};

pub const MAX_DATA: usize = 16 * 1024;
pub const MAX_SNAP: usize = 240 * 1024;

// `LIMITS`: ceilings that keep anyone holding the URL from filling the database or the bill.
/// Records accepted per UTC day.
pub const DAY_RECS: f64 = 150_000.0;
/// Request bytes (UTF-16 code units of the body) accepted per UTC day.
pub const DAY_BYTES: f64 = 300.0 * 1024.0 * 1024.0;
/// Events stored per player.
pub const PLAYER_EVENTS: f64 = 200_000.0;
/// Snapshot bytes stored per player.
pub const PLAYER_SNAP_BYTES: f64 = 40.0 * 1024.0 * 1024.0;
/// Players the overview lists.
pub const OVERVIEW_PLAYERS: f64 = 500.0;
/// Host prefix of the preview version CI smoke-tests (`wrangler versions upload --preview-alias ci`).
const PREVIEW_HOST_PREFIX: &str = "ci-";

/// Statements per `DB.batch` when ingesting.
pub const BATCH: usize = 400;

/// The SQL of `worker/index.ts`, byte for byte.
pub mod sql {
    pub const UPSERT_PLAYER: &str = concat!(
        "INSERT INTO players (id, name, first_seen, last_seen, build, device) VALUES (?1, ?2, ?3, ?3, ?4, ?5)\n",
        "       ON CONFLICT(id) DO UPDATE SET last_seen = ?3, build = ?4, device = COALESCE(?5, device), name = COALESCE(?2, name)"
    );
    pub const UPSERT_SESSION: &str = concat!(
        "INSERT INTO sessions (id, player_id, started_at, last_at, build, device) VALUES (?1, ?2, ?3, ?3, ?4, ?5)\n",
        "       ON CONFLICT(id) DO UPDATE SET last_at = ?3"
    );
    pub const INSERT_SNAPSHOT: &str = "INSERT OR IGNORE INTO snapshots (id, player_id, session_id, at, gt, reason, night, age, play, size, save) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)";
    pub const INSERT_EVENT: &str = "INSERT OR IGNORE INTO events (id, player_id, session_id, kind, at, gt, data) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)";
    pub const UPSERT_QUOTA: &str = "INSERT INTO quota (day, recs, bytes) VALUES (?1, ?2, ?3) ON CONFLICT(day) DO UPDATE SET recs = recs + ?2, bytes = bytes + ?3";
    pub const ADMIT_FORGOTTEN: &str = "SELECT 1 FROM forgotten WHERE player_id = ?1";
    pub const ADMIT_QUOTA: &str = "SELECT recs, bytes FROM quota WHERE day = ?1";
    pub const ADMIT_EVENTS: &str = "SELECT COUNT(*) AS n FROM events WHERE player_id = ?1";
    pub const ADMIT_SNAPSHOT_BYTES: &str =
        "SELECT COALESCE(SUM(size), 0) AS n FROM snapshots WHERE player_id = ?1";
    pub const TOMBSTONE: &str = "INSERT OR REPLACE INTO forgotten (player_id, at) VALUES (?1, ?2)";
    pub const FORGET: [&str; 4] = [
        "DELETE FROM events WHERE player_id = ?1",
        "DELETE FROM snapshots WHERE player_id = ?1",
        "DELETE FROM sessions WHERE player_id = ?1",
        "DELETE FROM players WHERE id = ?1",
    ];
    pub const OVERVIEW_PLAYERS: &str = concat!(
        "SELECT p.id, p.name, p.first_seen, p.last_seen, p.build, p.device,\n",
        "          (SELECT COUNT(*) FROM sessions s WHERE s.player_id = p.id) AS sessions,\n",
        "          (SELECT json_object('play', json_extract(data, '$.play'), 'night', json_extract(data, '$.night'), 'age', json_extract(data, '$.age'), 'codex', json_extract(data, '$.codex'))\n",
        "             FROM events e WHERE e.player_id = p.id AND e.kind = 'metric' ORDER BY e.at DESC LIMIT 1) AS last_metric,\n",
        "          (SELECT COUNT(*) FROM events e WHERE e.player_id = p.id AND e.kind = 'err') AS errors,\n",
        "          (SELECT COUNT(*) FROM events e WHERE e.player_id = p.id AND e.kind = 'flag') AS flags,\n",
        "          (SELECT COUNT(*) FROM snapshots n WHERE n.player_id = p.id) AS snapshots\n",
        "         FROM players p ORDER BY p.last_seen DESC LIMIT ?1"
    );
    pub const OVERVIEW_MILESTONES: &str = concat!(
        "SELECT player_id, json_object('id', json_extract(data, '$.id'), 'play', json_extract(data, '$.play'), 'late', json_extract(data, '$.late')) AS data, gt, at\n",
        "         FROM events WHERE kind = 'milestone' ORDER BY at LIMIT 20000"
    );
    pub const OVERVIEW_ERRORS: &str = "SELECT e.player_id, p.name, e.data, e.at FROM events e LEFT JOIN players p ON p.id = e.player_id WHERE e.kind = 'err' ORDER BY e.at DESC LIMIT 50";
    pub const PLAYER: &str = "SELECT * FROM players WHERE id = ?1";
    pub const PLAYER_SESSIONS: &str =
        "SELECT * FROM sessions WHERE player_id = ?1 ORDER BY started_at";
    pub const PLAYER_SNAPSHOTS: &str = "SELECT id, session_id, at, gt, reason, night, age, play, size FROM snapshots WHERE player_id = ?1 ORDER BY at";
    pub const PLAYER_EVENTS: &str = "SELECT id, session_id, kind, at, gt, data FROM events WHERE player_id = ?1 AND kind != 'metric' ORDER BY at, id LIMIT 30000";
    pub const PLAYER_METRICS: &str = "SELECT at, gt, data FROM events WHERE player_id = ?1 AND kind = 'metric' ORDER BY at LIMIT 20000";
    pub const SNAPSHOT: &str = "SELECT * FROM snapshots WHERE id = ?1";
}

/// The rate-limit bindings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limiter {
    /// `INGEST_LIMIT`, keyed by player.
    Ingest,
    /// `INGEST_IP_LIMIT`, keyed by client IP.
    IngestIp,
    /// `ADMIN_LIMIT`, keyed by client IP.
    Admin,
}

impl Limiter {
    pub fn binding(self) -> &'static str {
        match self {
            Limiter::Ingest => "INGEST_LIMIT",
            Limiter::IngestIp => "INGEST_IP_LIMIT",
            Limiter::Admin => "ADMIN_LIMIT",
        }
    }
}

/// A value bound to a D1 statement.
#[derive(Debug, Clone, PartialEq)]
pub enum Param {
    Null,
    Num(f64),
    Str(JsStr),
}

/// A statement and the values `.bind()` gets (no `.bind()` call at all when there are none).
#[derive(Debug, Clone, PartialEq)]
pub struct Stmt {
    pub sql: &'static str,
    pub params: Vec<Param>,
}

/// A response body: text made here, or JSON the host printed from its own values.
#[derive(Debug, PartialEq)]
pub enum Body<T> {
    Text(String),
    Json(T),
}

/// What the Worker answers.
#[derive(Debug, PartialEq)]
pub enum Outcome<T> {
    /// `env.ASSETS.fetch(req)`.
    Assets,
    /// `json(body, status)`: `content-type: application/json`, `cache-control: no-store`.
    Json { status: u16, body: Body<T> },
}

/// The runtime as the handler sees it: the request, the bindings, and JavaScript values it passes
/// through untouched (D1 rows go back out exactly as D1 returned them).
#[allow(async_fn_in_trait)]
pub trait Host {
    /// Whatever JavaScript threw.
    type Error;
    /// A JavaScript value from D1: a `results` array or a row.
    type Value;
    /// A prepared (and bound) D1 statement.
    type Prepared;
    /// The result of `JSON.stringify`.
    type Text;

    /// `req.method`.
    fn method(&self) -> String;
    /// `req.headers.get(name)`.
    fn header(&self, name: &str) -> Result<Option<String>, Self::Error>;
    /// `req.text()`.
    async fn text(&self) -> Result<String, Self::Error>;
    /// `env.<limiter>.limit({ key })`, made at once (so two can be in flight, as in `Promise.all`);
    /// the future resolves to a truthy `success`.
    fn limit(&self, limiter: Limiter, key: &str)
    -> impl Future<Output = Result<bool, Self::Error>>;
    /// `env.ADMIN_TOKEN`, if truthy.
    fn admin_token(&self) -> Option<String>;
    /// `Date.now()`.
    fn now(&self) -> f64;
    /// `env.DB.prepare(sql).bind(...params)`.
    fn prepare(&self, stmt: &Stmt) -> Result<Self::Prepared, Self::Error>;
    /// `env.DB.batch(stmts)`, each result's `results`.
    async fn batch(&self, stmts: &[Self::Prepared]) -> Result<Vec<Self::Value>, Self::Error>;
    /// `stmt.first()`.
    async fn first(&self, stmt: &Self::Prepared) -> Result<Self::Value, Self::Error>;
    /// `rows.length`.
    fn len(&self, rows: &Self::Value) -> usize;
    /// `rows[i]`.
    fn at(&self, rows: &Self::Value, i: usize) -> Self::Value;
    /// `!!v`.
    fn truthy(&self, v: &Self::Value) -> bool;
    /// `v === null || v === undefined`.
    fn nullish(&self, v: &Self::Value) -> bool;
    /// `row[key]`.
    fn get(&self, row: &Self::Value, key: &str) -> Self::Value;
    /// `Number(v)`.
    fn number(&self, v: &Self::Value) -> f64;
    /// `v + n > limit`, with JavaScript's `+` and `>`.
    fn sum_exceeds(&self, v: &Self::Value, n: f64, limit: f64) -> bool;
    /// An object literal.
    fn object(&self, fields: Vec<(&'static str, Self::Value)>) -> Self::Value;
    /// `JSON.stringify(v)`.
    fn stringify(&self, v: &Self::Value) -> Result<Self::Text, Self::Error>;
    /// A JavaScript error, as `new <name>(message)`.
    fn throw(&self, name: &str, message: &str) -> Self::Error;
    /// What `JSON.parse(src)` throws.
    fn json_parse_error(&self, src: &str) -> Self::Error;
    /// `console.error('api error', pathname, e)`.
    fn log_error(&self, pathname: &str, e: &Self::Error);
}

/// The Worker's `fetch` for a request whose URL has this pathname.
pub async fn handle<H: Host>(host: &H, pathname: &str) -> Outcome<H::Text> {
    if !pathname.starts_with("/api/") {
        return Outcome::Assets;
    }
    match route(host, pathname).await {
        Ok(outcome) => outcome,
        Err(e) => {
            host.log_error(pathname, &e);
            error(500, "server error")
        }
    }
}

fn text<T>(status: u16, body: String) -> Outcome<T> {
    Outcome::Json {
        status,
        body: Body::Text(body),
    }
}

/// `json({ error: message }, status)`.
fn error<T>(status: u16, message: &str) -> Outcome<T> {
    let mut body = String::from("{\"error\":");
    js::quote(&JsStr::new(message), &mut body);
    body.push('}');
    text(status, body)
}

/// `json(value)` for a value the host prints.
fn json<T>(printed: T) -> Outcome<T> {
    Outcome::Json {
        status: 200,
        body: Body::Json(printed),
    }
}

async fn route<H: Host>(host: &H, pathname: &str) -> Result<Outcome<H::Text>, H::Error> {
    let method = host.method();
    if pathname == "/api/ingest" && method == "POST" {
        let Some(body) = read_body(host).await? else {
            return Ok(error(413, "too large"));
        };
        let batch = match schema::parse_batch(&body) {
            Ok(batch) => batch,
            Err(e) => return Ok(error(400, e)),
        };
        // The deploy's smoke test plays the new version at its "ci-" preview address before it goes
        // live; its play is answered but not kept, so it never shows up as a player.
        if host
            .header("host")?
            .is_some_and(|h| h.starts_with(PREVIEW_HOST_PREFIX))
        {
            return Ok(text(200, "{\"ok\":true,\"stored\":0}".into()));
        }
        let ip = host
            .header("cf-connecting-ip")?
            .unwrap_or_else(|| "local".into());
        let by_player = host.limit(Limiter::Ingest, &batch.player);
        let by_ip = host.limit(Limiter::IngestIp, &ip);
        let (by_player, by_ip) = (by_player.await?, by_ip.await?);
        if !by_player || !by_ip {
            return Ok(error(429, "slow down"));
        }
        let day = js::iso_day(host.now()).map_err(|t| host.throw(t.name(), t.message()))?;
        let bytes = schema::js_len(&body);
        if let Some((status, refusal)) = admit(host, &batch, bytes, &day).await? {
            return Ok(error(status, refusal));
        }
        let stored = ingest(host, &batch, bytes, &day).await?;
        return Ok(text(200, format!("{{\"ok\":true,\"stored\":{stored}}}")));
    }
    if pathname == "/api/forget" && method == "POST" {
        let body = read_body(host).await?;
        let Some(player) = forget_player(host, body.as_deref())? else {
            return Ok(error(400, "bad player"));
        };
        if !host.limit(Limiter::Ingest, &player).await? {
            return Ok(error(429, "slow down"));
        }
        forget(host, &player).await?;
        return Ok(text(200, r#"{"ok":true}"#.into()));
    }
    if let Some(path) = pathname.strip_prefix("/api/admin/") {
        let ip = host
            .header("cf-connecting-ip")?
            .unwrap_or_else(|| "local".into());
        if !host.limit(Limiter::Admin, &ip).await? {
            return Ok(error(429, "slow down"));
        }
        if !schema::check_admin(
            host.header("authorization")?.as_deref(),
            host.admin_token().as_deref(),
        ) {
            return Ok(error(401, "unauthorized"));
        }
        return admin(host, path, &method).await;
    }
    Ok(error(404, "not found"))
}

/// `readBody`: the body, unless `content-length` or the text is over [`MAX_BODY`].
async fn read_body<H: Host>(host: &H) -> Result<Option<String>, H::Error> {
    let len = host.header("content-length")?;
    if js::string_to_number(&JsStr::new(len.as_deref().unwrap_or("0"))) > MAX_BODY as f64 {
        return Ok(None);
    }
    let text = host.text().await?;
    Ok((schema::js_len(&text) <= MAX_BODY).then_some(text))
}

/// `body ? JSON.parse(body).player : null`, kept when it is an id.
fn forget_player<H: Host>(host: &H, body: Option<&str>) -> Result<Option<String>, H::Error> {
    let Some(body) = body.filter(|b| !b.is_empty()) else {
        return Ok(None);
    };
    let player = match js::parse(body) {
        None => return Err(host.json_parse_error(body)),
        Some(Json::Null) => {
            return Err(host.throw(
                "TypeError",
                "Cannot read properties of null (reading 'player')",
            ));
        }
        Some(Json::Obj(mut o)) => o.take("player"),
        Some(_) => None,
    };
    Ok(match player {
        Some(Json::Str(p)) if schema::is_id(&p) => Some(String::from_utf16_lossy(&p.0)),
        _ => None,
    })
}

/// `Number(x) || 0`.
fn or_zero(x: f64) -> f64 {
    if x.is_nan() || x == 0.0 { 0.0 } else { x }
}

/// The statements `ingest` runs for a batch of `bytes` (the body's length) on `day`, and how many
/// records it stores.
pub fn plan_ingest(
    b: &Batch,
    now: f64,
    day: &str,
    bytes: usize,
) -> Result<(Vec<Stmt>, usize), Throw> {
    let device = b.device.as_ref().map_or(Param::Null, |d| {
        Param::Str(JsStr::new(&js::stringify_obj(d)))
    });
    let player = Param::Str(JsStr::new(&b.player));
    let session = Param::Str(JsStr::new(&b.session));
    let build = Param::Str(b.build.clone());
    let name = b.name.clone().map_or(Param::Null, Param::Str);
    let mut stmts = vec![
        Stmt {
            sql: sql::UPSERT_PLAYER,
            params: vec![
                player.clone(),
                name,
                Param::Num(now),
                build.clone(),
                device.clone(),
            ],
        },
        Stmt {
            sql: sql::UPSERT_SESSION,
            params: vec![
                session.clone(),
                player.clone(),
                Param::Num(now),
                build,
                device,
            ],
        },
        // The day's quota grows in the same batch as the records it counts.
        Stmt {
            sql: sql::UPSERT_QUOTA,
            params: vec![
                Param::Str(JsStr::new(day)),
                Param::Num(b.recs.len() as f64),
                Param::Num(bytes as f64),
            ],
        },
    ];
    let mut stored = 0;
    for r in &b.recs {
        let (i, at, gt) = (
            Param::Str(JsStr::new(&r.i)),
            Param::Num(r.at),
            Param::Num(r.gt),
        );
        if r.k == "snap" {
            // `!d || typeof d.save !== 'string'`: only an object with a string `save` qualifies.
            let Some(Json::Obj(d)) = &r.d else { continue };
            let Some(Json::Str(save)) = d.get("save") else {
                continue;
            };
            if save.len() > MAX_SNAP {
                continue;
            }
            let reason = match d.get("reason") {
                None | Some(Json::Null) => JsStr::default(),
                Some(v) => js::to_string(v)?,
            };
            let number = |key| js::to_number(d.get(key)).map(or_zero);
            let (night, age, play) = (number("night")?, number("age")?, number("play")?);
            stmts.push(Stmt {
                sql: sql::INSERT_SNAPSHOT,
                params: vec![
                    i,
                    player.clone(),
                    session.clone(),
                    at,
                    gt,
                    Param::Str(reason.prefix(24)),
                    Param::Num(night),
                    Param::Num(age),
                    Param::Num(play),
                    Param::Num(save.len() as f64),
                    Param::Str(save.clone()),
                ],
            });
        } else {
            let data = r.d.as_ref().map(js::stringify_checked).transpose()?;
            let data = data.map(|d| JsStr::new(&d));
            if data.as_ref().is_some_and(|d| d.len() > MAX_DATA) {
                continue;
            }
            let data = data.map_or(Param::Null, Param::Str);
            stmts.push(Stmt {
                sql: sql::INSERT_EVENT,
                params: vec![
                    i,
                    player.clone(),
                    session.clone(),
                    Param::Str(JsStr::new(&r.k)),
                    at,
                    gt,
                    data,
                ],
            });
        }
        stored += 1;
    }
    Ok((stmts, stored))
}

fn prepare<H: Host>(host: &H, stmts: &[Stmt]) -> Result<Vec<H::Prepared>, H::Error> {
    stmts.iter().map(|s| host.prepare(s)).collect()
}

/// `admit`: deleted players stay deleted; daily and per-player ceilings hold. `Some` is the refusal.
async fn admit<H: Host>(
    host: &H,
    b: &Batch,
    bytes: usize,
    day: &str,
) -> Result<Option<(u16, &'static str)>, H::Error> {
    let player = Param::Str(JsStr::new(&b.player));
    let stmts = [
        (sql::ADMIT_FORGOTTEN, player.clone()),
        (sql::ADMIT_QUOTA, Param::Str(JsStr::new(day))),
        (sql::ADMIT_EVENTS, player.clone()),
        (sql::ADMIT_SNAPSHOT_BYTES, player),
    ]
    .map(|(sql, param)| Stmt {
        sql,
        params: vec![param],
    });
    let [gone, quota, events, snaps] = results(host, host.batch(&prepare(host, &stmts)?).await?)?;
    if host.len(&gone) > 0 {
        return Ok(Some((410, "deleted")));
    }
    let (recs, bytes) = (b.recs.len() as f64, bytes as f64);
    // `quota.results[0] ?? { recs: 0, bytes: 0 }`.
    let q = host.at(&quota, 0);
    let over_day = if host.nullish(&q) {
        recs > DAY_RECS || bytes > DAY_BYTES
    } else {
        host.sum_exceeds(&host.get(&q, "recs"), recs, DAY_RECS)
            || host.sum_exceeds(&host.get(&q, "bytes"), bytes, DAY_BYTES)
    };
    if over_day {
        return Ok(Some((503, "daily quota")));
    }
    // `Number(r.results[0]?.n ?? 0)`.
    let n = |rows: &H::Value| {
        let row = host.at(rows, 0);
        let n = if host.nullish(&row) {
            row
        } else {
            host.get(&row, "n")
        };
        if host.nullish(&n) {
            0.0
        } else {
            host.number(&n)
        }
    };
    if n(&events) + recs > PLAYER_EVENTS || n(&snaps) + bytes > PLAYER_SNAP_BYTES {
        return Ok(Some((413, "player full")));
    }
    Ok(None)
}

async fn ingest<H: Host>(host: &H, b: &Batch, bytes: usize, day: &str) -> Result<usize, H::Error> {
    let (stmts, stored) =
        plan_ingest(b, host.now(), day, bytes).map_err(|t| host.throw(t.name(), t.message()))?;
    // All statements are prepared before the first batch runs, as in the TypeScript.
    let prepared = prepare(host, &stmts)?;
    for chunk in prepared.chunks(BATCH) {
        host.batch(chunk).await?;
    }
    Ok(stored)
}

/// `forget`: everything the player sent, gone, and a tombstone so later uploads are refused.
async fn forget<H: Host>(host: &H, player: &str) -> Result<(), H::Error> {
    let player = Param::Str(JsStr::new(player));
    let mut stmts: Vec<Stmt> = sql::FORGET
        .map(|sql| Stmt {
            sql,
            params: vec![player.clone()],
        })
        .to_vec();
    stmts.push(Stmt {
        sql: sql::TOMBSTONE,
        params: vec![player, Param::Num(host.now())],
    });
    host.batch(&prepare(host, &stmts)?).await?;
    Ok(())
}

/// The `results` of a batch, destructured.
fn results<H: Host, const N: usize>(
    host: &H,
    results: Vec<H::Value>,
) -> Result<[H::Value; N], H::Error> {
    results.try_into().map_err(|_| {
        host.throw(
            "TypeError",
            "Cannot read properties of undefined (reading 'results')",
        )
    })
}

/// `/api/admin/<path>`, after the rate limit and the token check.
async fn admin<H: Host>(host: &H, path: &str, method: &str) -> Result<Outcome<H::Text>, H::Error> {
    if method == "GET" && path == "overview" {
        let stmts = [
            (sql::OVERVIEW_PLAYERS, vec![Param::Num(OVERVIEW_PLAYERS)]),
            (sql::OVERVIEW_MILESTONES, vec![]),
            (sql::OVERVIEW_ERRORS, vec![]),
        ]
        .map(|(sql, params)| Stmt { sql, params });
        let [players, milestones, errors] =
            results(host, host.batch(&prepare(host, &stmts)?).await?)?;
        let body = host.object(vec![
            ("players", players),
            ("milestones", milestones),
            ("errors", errors),
        ]);
        return Ok(json(host.stringify(&body)?));
    }
    // `^player\/([\w.:-]{1,64})$` and `^snapshot\/([\w.:-]{1,64})$`.
    let id = |prefix: &str| {
        path.strip_prefix(prefix)
            .filter(|id| schema::is_id(&JsStr::new(id)))
    };
    if let Some(id) = id("player/") {
        if method == "GET" {
            let bound = |sql| Stmt {
                sql,
                params: vec![Param::Str(JsStr::new(id))],
            };
            let stmts = [
                sql::PLAYER,
                sql::PLAYER_SESSIONS,
                sql::PLAYER_SNAPSHOTS,
                sql::PLAYER_EVENTS,
                sql::PLAYER_METRICS,
            ]
            .map(bound);
            let [player, sessions, snapshots, events, metrics] =
                results(host, host.batch(&prepare(host, &stmts)?).await?)?;
            if host.len(&player) == 0 {
                return Ok(error(404, "no such player"));
            }
            let fields = vec![
                ("player", host.at(&player, 0)),
                ("sessions", sessions),
                ("snapshots", snapshots),
                ("events", events),
                ("metrics", metrics),
            ];
            return Ok(json(host.stringify(&host.object(fields))?));
        }
        if method == "DELETE" {
            forget(host, id).await?;
            return Ok(text(200, r#"{"ok":true}"#.into()));
        }
    }
    if let Some(id) = id("snapshot/")
        && method == "GET"
    {
        let stmt = host.prepare(&Stmt {
            sql: sql::SNAPSHOT,
            params: vec![Param::Str(JsStr::new(id))],
        })?;
        let row = host.first(&stmt).await?;
        return Ok(if host.truthy(&row) {
            json(host.stringify(&row)?)
        } else {
            error(404, "no such snapshot")
        });
    }
    Ok(error(404, "not found"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::js;
    use crate::mock::{Call, Limit, Mock, block_on};
    use serde_json::{Value, json};

    fn run(host: &Mock, pathname: &str) -> (u16, String) {
        match block_on(handle(host, pathname)) {
            Outcome::Assets => (0, "assets".into()),
            Outcome::Json {
                status,
                body: Body::Text(t) | Body::Json(t),
            } => (status, t),
        }
    }

    fn s(x: &str) -> Param {
        Param::Str(JsStr::new(x))
    }

    fn rows(v: Value) -> Json {
        js::parse(&v.to_string()).unwrap()
    }

    fn batch_body(recs: Value) -> String {
        json!({ "v": 1, "player": "p1", "session": "s1", "build": "b", "recs": recs }).to_string()
    }

    /// `new Date(1.8e12).toISOString().slice(0, 10)`: the mock's clock.
    const DAY: &str = "2027-01-15";

    /// `body.length`.
    fn units(text: &str) -> f64 {
        text.encode_utf16().count() as f64
    }

    /// The statements `admit` reads before anything is written.
    fn admit_stmts(player: &str) -> Vec<Stmt> {
        vec![
            Stmt {
                sql: sql::ADMIT_FORGOTTEN,
                params: vec![s(player)],
            },
            Stmt {
                sql: sql::ADMIT_QUOTA,
                params: vec![s(DAY)],
            },
            Stmt {
                sql: sql::ADMIT_EVENTS,
                params: vec![s(player)],
            },
            Stmt {
                sql: sql::ADMIT_SNAPSHOT_BYTES,
                params: vec![s(player)],
            },
        ]
    }

    /// `forget`: four deletes and the tombstone.
    fn forget_stmts(player: &str) -> Vec<Stmt> {
        let mut stmts: Vec<Stmt> = sql::FORGET
            .map(|sql| Stmt {
                sql,
                params: vec![s(player)],
            })
            .to_vec();
        stmts.push(Stmt {
            sql: sql::TOMBSTONE,
            params: vec![s(player), Param::Num(1.8e12)],
        });
        stmts
    }

    fn limits(player: &str, ip: &str) -> [Call; 2] {
        [
            Call::Limit(Limiter::Ingest, player.into()),
            Call::Limit(Limiter::IngestIp, ip.into()),
        ]
    }

    fn batches(m: &Mock) -> Vec<Vec<Stmt>> {
        m.calls()
            .into_iter()
            .filter_map(|c| {
                if let Call::Batch(b) = c {
                    Some(b)
                } else {
                    None
                }
            })
            .collect()
    }

    #[test]
    fn only_api_paths_reach_the_handler() {
        for path in ["/", "/admin/", "/api", "/apix/ingest", "/index.html"] {
            let m = Mock::new("POST");
            assert_eq!(run(&m, path), (0, "assets".into()), "{path}");
            assert!(m.calls().is_empty());
        }
    }

    #[test]
    fn unknown_routes_and_methods_are_404() {
        for (method, path) in [
            ("GET", "/api/ingest"),
            ("PUT", "/api/forget"),
            ("POST", "/api/"),
            ("POST", "/api/ingest/"),
            ("GET", "/api/nope"),
            ("POST", "/api/admin"),
        ] {
            let m = Mock::new(method);
            assert_eq!(
                run(&m, path),
                (404, r#"{"error":"not found"}"#.into()),
                "{method} {path}"
            );
            assert!(m.calls().is_empty());
        }
    }

    #[test]
    fn ingest_stores_a_batch() {
        let body = json!({ "v": 1, "player": "p1", "session": "s1", "build": "b", "name": "Sam", "device": { "w": 390 }, "recs": [{ "i": "s1.1", "k": "act", "at": 5.5, "gt": 1, "d": { "c": "crank" } }] }).to_string();
        let m = Mock::new("POST").body(&body);
        assert_eq!(
            run(&m, "/api/ingest"),
            (200, r#"{"ok":true,"stored":1}"#.into())
        );
        let device = s(r#"{"w":390}"#);
        let [by_player, by_ip] = limits("p1", "local");
        assert_eq!(
            m.calls(),
            [
                by_player,
                by_ip,
                Call::Batch(admit_stmts("p1")),
                Call::Batch(vec![
                    Stmt {
                        sql: sql::UPSERT_PLAYER,
                        params: vec![
                            s("p1"),
                            s("Sam"),
                            Param::Num(1.8e12),
                            s("b"),
                            device.clone()
                        ]
                    },
                    Stmt {
                        sql: sql::UPSERT_SESSION,
                        params: vec![s("s1"), s("p1"), Param::Num(1.8e12), s("b"), device]
                    },
                    Stmt {
                        sql: sql::UPSERT_QUOTA,
                        params: vec![s(DAY), Param::Num(1.0), Param::Num(units(&body))]
                    },
                    Stmt {
                        sql: sql::INSERT_EVENT,
                        params: vec![
                            s("s1.1"),
                            s("p1"),
                            s("s1"),
                            s("act"),
                            Param::Num(6.0),
                            Param::Num(1.0),
                            s(r#"{"c":"crank"}"#)
                        ]
                    },
                ]),
            ]
        );
    }

    #[test]
    fn ingest_at_the_ci_preview_address_keeps_nothing() {
        let body = json!({ "v": 1, "player": "p1", "session": "s1", "build": "b", "name": "Sam", "device": { "w": 390 }, "recs": [{ "i": "s1.1", "k": "act", "at": 5.5, "gt": 1, "d": { "c": "crank" } }] }).to_string();
        let m = Mock::new("POST")
            .header("host", "ci-brass-heavens-dev.example.workers.dev")
            .body(&body);
        assert_eq!(
            run(&m, "/api/ingest"),
            (200, r#"{"ok":true,"stored":0}"#.into())
        );
        assert_eq!(m.calls(), []);
        // A bad batch is still refused there, as anywhere.
        let m = Mock::new("POST")
            .header("host", "ci-brass-heavens-dev.example.workers.dev")
            .body("{}");
        assert_eq!(run(&m, "/api/ingest").0, 400);
    }

    #[test]
    fn ingest_rejects_before_rate_limiting() {
        let m = Mock::new("POST")
            .header("content-length", "262145")
            .body("{}");
        assert_eq!(
            run(&m, "/api/ingest"),
            (413, r#"{"error":"too large"}"#.into())
        );
        let m = Mock::new("POST")
            .header("content-length", " 0x40001 ")
            .body("{}");
        assert_eq!(
            run(&m, "/api/ingest"),
            (413, r#"{"error":"too large"}"#.into())
        );
        let m = Mock::new("POST").body(&"x".repeat(262_145));
        assert_eq!(
            run(&m, "/api/ingest"),
            (413, r#"{"error":"too large"}"#.into())
        );
        let m = Mock::new("POST").header("content-length", "lots").body("{");
        assert_eq!(
            run(&m, "/api/ingest"),
            (400, r#"{"error":"not JSON"}"#.into())
        );
        let m = Mock::new("POST").body(r#"{"v":2}"#);
        assert_eq!(
            run(&m, "/api/ingest"),
            (400, r#"{"error":"bad version"}"#.into())
        );
        assert!(m.calls().is_empty());
    }

    #[test]
    fn ingest_rate_limits_by_player_and_by_ip() {
        // `Promise.all`: both limiters are asked, whatever the first answers.
        for (by_player, by_ip) in [
            (Limit::Block, Limit::Pass),
            (Limit::Pass, Limit::Block),
            (Limit::Block, Limit::Block),
        ] {
            let m = Mock {
                ingest_limit: by_player,
                ip_limit: by_ip,
                ..Mock::new("POST")
                    .header("cf-connecting-ip", "203.0.113.9")
                    .body(&batch_body(json!([])))
            };
            assert_eq!(
                run(&m, "/api/ingest"),
                (429, r#"{"error":"slow down"}"#.into())
            );
            assert_eq!(m.calls(), limits("p1", "203.0.113.9"));
        }
        let m = Mock {
            ip_limit: Limit::Throw,
            ..Mock::new("POST")
                .header("cf-connecting-ip", "")
                .body(&batch_body(json!([])))
        };
        assert_eq!(
            run(&m, "/api/ingest"),
            (500, r#"{"error":"server error"}"#.into())
        );
        let [by_player, by_ip] = limits("p1", "");
        assert_eq!(
            m.calls(),
            [by_player, by_ip, Call::Logged("Error: limiter down".into())]
        );
    }

    /// An ingest of one record, after D1 answered `admit` with these `results`.
    fn admitted(results: Value) -> (u16, String, Mock) {
        let body = batch_body(json!([{ "i": "r", "k": "ui", "at": 1, "gt": 0 }]));
        let m = Mock::new("POST").body(&body);
        if let Json::Arr(r) = rows(results) {
            m.results.borrow_mut().extend(r.0.iter().cloned());
        }
        let (status, text) = run(&m, "/api/ingest");
        (status, text, m)
    }

    #[test]
    fn deleted_players_stay_deleted() {
        let (status, text, m) = admitted(json!([[{ "1": 1 }]]));
        assert_eq!((status, text.as_str()), (410, r#"{"error":"deleted"}"#));
        assert_eq!(batches(&m), [admit_stmts("p1")]);
    }

    #[test]
    fn the_daily_quota_holds() {
        let body = units(&batch_body(
            json!([{ "i": "r", "k": "ui", "at": 1, "gt": 0 }]),
        ));
        let quota =
            |recs: Value, bytes: Value| admitted(json!([[], [{ "recs": recs, "bytes": bytes }]])).0;
        assert_eq!(quota(json!(149_999), json!(0)), 200);
        assert_eq!(quota(json!(150_000), json!(0)), 503);
        assert_eq!(quota(json!(0), json!(DAY_BYTES - body)), 200);
        assert_eq!(quota(json!(0), json!(DAY_BYTES - body + 1.0)), 503);
        // JavaScript's `+` and `>`: "150000" + 1 is "1500001", over the limit; null + 1 is 1.
        assert_eq!(quota(json!("150000"), json!(0)), 503);
        assert_eq!(quota(json!("5"), json!(0)), 200);
        assert_eq!(quota(json!(null), json!(null)), 200);
        let (status, text, _) = admitted(json!([[], [{ "recs": 150_000, "bytes": 0 }]]));
        assert_eq!((status, text.as_str()), (503, r#"{"error":"daily quota"}"#));
    }

    #[test]
    fn players_have_ceilings() {
        let body = units(&batch_body(
            json!([{ "i": "r", "k": "ui", "at": 1, "gt": 0 }]),
        ));
        let events = |n: Value| admitted(json!([[], [], [{ "n": n }]])).0;
        assert_eq!(events(json!(199_999)), 200);
        assert_eq!(events(json!(200_000)), 413);
        // `Number(n ?? 0)`.
        assert_eq!(events(json!("200000")), 413);
        assert_eq!(events(json!(null)), 200);
        assert_eq!(events(json!("lots")), 200);
        let snaps = |n: Value| admitted(json!([[], [], [], [{ "n": n }]])).0;
        assert_eq!(snaps(json!(PLAYER_SNAP_BYTES - body)), 200);
        assert_eq!(snaps(json!(PLAYER_SNAP_BYTES - body + 1.0)), 413);
        let (status, text, m) = admitted(json!([[], [], [{ "n": 200_000 }]]));
        assert_eq!((status, text.as_str()), (413, r#"{"error":"player full"}"#));
        assert_eq!(batches(&m).len(), 1);
    }

    #[test]
    fn the_day_comes_from_the_clock() {
        for (now, day) in [
            (0.0, "1970-01-01"),
            (-1.0, "1969-12-31"),
            (8.64e15, "+275760-09"),
        ] {
            let m = Mock {
                now,
                ..Mock::new("POST").body(&batch_body(json!([])))
            };
            assert_eq!(run(&m, "/api/ingest").0, 200);
            assert_eq!(batches(&m)[0][1].params, [s(day)]);
        }
        let m = Mock {
            now: 1e21,
            ..Mock::new("POST").body(&batch_body(json!([])))
        };
        assert_eq!(run(&m, "/api/ingest").0, 500);
        assert_eq!(
            m.calls().last(),
            Some(&Call::Logged("RangeError: Invalid time value".into()))
        );
    }

    #[test]
    fn ingest_writes_in_batches_of_400() {
        let recs = |n: usize| -> Vec<Value> {
            (0..n)
                .map(|n| json!({ "i": format!("r.{n}"), "k": "ui", "at": n, "gt": n }))
                .collect()
        };
        let m = Mock::new("POST").body(&batch_body(json!(recs(500))));
        assert_eq!(
            run(&m, "/api/ingest"),
            (200, r#"{"ok":true,"stored":500}"#.into())
        );
        // admit's reads, then 3 + 500 statements in batches of 400.
        assert_eq!(
            batches(&m).iter().map(Vec::len).collect::<Vec<_>>(),
            [4, 400, 103]
        );
        let m = Mock::new("POST").body(&batch_body(json!(recs(501))));
        assert_eq!(
            run(&m, "/api/ingest"),
            (400, r#"{"error":"bad records"}"#.into())
        );
    }

    #[test]
    fn ingest_snapshots_and_skips() {
        let save = "BH1:abc";
        let recs = json!([
            { "i": "n1", "k": "snap", "at": 1, "gt": 2, "d": { "save": save, "reason": ["a", 1], "night": " 0x10 ", "age": [3], "play": "x" } },
            { "i": "n2", "k": "snap", "at": 1, "gt": 2, "d": { "save": 5 } },
            { "i": "n3", "k": "snap", "at": 1, "gt": 2, "d": "save" },
            { "i": "n4", "k": "snap", "at": 1, "gt": 2 },
            { "i": "e1", "k": "big", "at": 1, "gt": 2, "d": "x".repeat(MAX_DATA) },
            { "i": "e2", "k": "big", "at": 1, "gt": 2, "d": "x".repeat(MAX_DATA - 2) },
            { "i": "e3", "k": "none", "at": 1, "gt": 2 },
        ]);
        let body = batch_body(recs);
        let m = Mock::new("POST").body(&body);
        assert_eq!(
            run(&m, "/api/ingest"),
            (200, r#"{"ok":true,"stored":3}"#.into())
        );
        let b = &batches(&m)[1];
        assert_eq!(b.len(), 6);
        // The quota counts every record and the whole body, stored or not.
        assert_eq!(
            b[2].params,
            [s(DAY), Param::Num(7.0), Param::Num(units(&body))]
        );
        assert_eq!(
            b[3],
            Stmt {
                sql: sql::INSERT_SNAPSHOT,
                params: vec![
                    s("n1"),
                    s("p1"),
                    s("s1"),
                    Param::Num(1.0),
                    Param::Num(2.0),
                    s("a,1"),
                    Param::Num(16.0),
                    Param::Num(3.0),
                    Param::Num(0.0),
                    Param::Num(7.0),
                    s(save)
                ],
            }
        );
        assert_eq!(b[4].params[0], s("e2"));
        assert_eq!(
            b[5].params,
            vec![
                s("e3"),
                s("p1"),
                s("s1"),
                s("none"),
                Param::Num(1.0),
                Param::Num(2.0),
                Param::Null
            ]
        );
    }

    #[test]
    fn ingest_throws_where_javascript_would() {
        let recs = json!([{ "i": "n1", "k": "snap", "at": 1, "gt": 2, "d": { "save": "s", "night": { "toString": 1 } } }]);
        let m = Mock::new("POST").body(&batch_body(recs));
        assert_eq!(
            run(&m, "/api/ingest"),
            (500, r#"{"error":"server error"}"#.into())
        );
        let [by_player, by_ip] = limits("p1", "local");
        assert_eq!(
            m.calls(),
            [
                by_player,
                by_ip,
                Call::Batch(admit_stmts("p1")),
                Call::Logged("TypeError: Cannot convert object to primitive value".into())
            ]
        );
    }

    #[test]
    fn forget_deletes_a_player() {
        let m = Mock::new("POST").body(r#"{"player":"p1"}"#);
        assert_eq!(run(&m, "/api/forget"), (200, r#"{"ok":true}"#.into()));
        assert_eq!(
            m.calls(),
            [
                Call::Limit(Limiter::Ingest, "p1".into()),
                Call::Batch(forget_stmts("p1"))
            ]
        );
    }

    #[test]
    fn forget_answers_bad_bodies_as_javascript_did() {
        for (body, status) in [
            ("", 400),
            ("{}", 400),
            ("[]", 400),
            ("\"p1\"", 400),
            ("7", 400),
            (r#"{"player":7}"#, 400),
            (r#"{"player":"a b"}"#, 400),
            ("null", 500),
            ("{", 500),
            ("", 400),
        ] {
            let m = Mock::new("POST").body(body);
            assert_eq!(run(&m, "/api/forget").0, status, "{body:?}");
            assert!(
                m.calls().iter().all(|c| matches!(c, Call::Logged(_))),
                "{body:?}"
            );
        }
        let m = Mock::new("POST")
            .header("content-length", "300000")
            .body(r#"{"player":"p1"}"#);
        assert_eq!(
            run(&m, "/api/forget"),
            (400, r#"{"error":"bad player"}"#.into())
        );
        let m = Mock {
            ingest_limit: Limit::Block,
            ..Mock::new("POST").body(r#"{"player":"p1"}"#)
        };
        assert_eq!(
            run(&m, "/api/forget"),
            (429, r#"{"error":"slow down"}"#.into())
        );
    }

    #[test]
    fn admin_rate_limits_by_ip_then_checks_the_token() {
        let m = Mock::new("GET");
        assert_eq!(
            run(&m, "/api/admin/overview"),
            (401, r#"{"error":"unauthorized"}"#.into())
        );
        assert_eq!(m.calls(), [Call::Limit(Limiter::Admin, "local".into())]);
        let m = Mock {
            token: Some("t".into()),
            admin_limit: Limit::Block,
            ..Mock::new("GET")
                .header("cf-connecting-ip", "203.0.113.9")
                .header("authorization", "Bearer t")
        };
        assert_eq!(
            run(&m, "/api/admin/overview"),
            (429, r#"{"error":"slow down"}"#.into())
        );
        assert_eq!(
            m.calls(),
            [Call::Limit(Limiter::Admin, "203.0.113.9".into())]
        );
        let m = Mock {
            token: Some("t".into()),
            ..Mock::new("GET").header("authorization", "Bearer x")
        };
        assert_eq!(run(&m, "/api/admin/overview").0, 401);
    }

    fn admin(method: &str) -> Mock {
        Mock {
            token: Some("t".into()),
            ..Mock::new(method).header("authorization", "Bearer t")
        }
    }

    #[test]
    fn admin_overview() {
        let m = admin("GET");
        m.results.borrow_mut().extend([
            rows(json!([{ "id": "p1", "sessions": 2 }])),
            rows(json!([])),
            rows(json!([{ "data": null }])),
        ]);
        assert_eq!(run(&m, "/api/admin/overview"), (200, r#"{"players":[{"id":"p1","sessions":2}],"milestones":[],"errors":[{"data":null}]}"#.into()));
        let stmts = vec![
            Stmt {
                sql: sql::OVERVIEW_PLAYERS,
                params: vec![Param::Num(500.0)],
            },
            Stmt {
                sql: sql::OVERVIEW_MILESTONES,
                params: vec![],
            },
            Stmt {
                sql: sql::OVERVIEW_ERRORS,
                params: vec![],
            },
        ];
        assert_eq!(m.calls()[1..], [Call::Batch(stmts)]);
    }

    #[test]
    fn admin_player() {
        let m = admin("GET");
        assert_eq!(
            run(&m, "/api/admin/player/p1"),
            (404, r#"{"error":"no such player"}"#.into())
        );
        let m = admin("GET");
        m.results.borrow_mut().extend([
            rows(json!([{ "id": "p1" }, { "id": "ignored" }])),
            rows(json!([1])),
            rows(json!([2])),
            rows(json!([3])),
            rows(json!([4])),
        ]);
        assert_eq!(run(&m, "/api/admin/player/p1"), (200, r#"{"player":{"id":"p1"},"sessions":[1],"snapshots":[2],"events":[3],"metrics":[4]}"#.into()));
        let sqls = [
            sql::PLAYER,
            sql::PLAYER_SESSIONS,
            sql::PLAYER_SNAPSHOTS,
            sql::PLAYER_EVENTS,
            sql::PLAYER_METRICS,
        ];
        assert_eq!(
            m.calls()[1..],
            [Call::Batch(
                sqls.map(|sql| Stmt {
                    sql,
                    params: vec![s("p1")]
                })
                .to_vec()
            )]
        );

        let m = admin("DELETE");
        assert_eq!(
            run(&m, "/api/admin/player/p1"),
            (200, r#"{"ok":true}"#.into())
        );
        assert_eq!(m.calls()[1..], [Call::Batch(forget_stmts("p1"))]);
    }

    #[test]
    fn admin_snapshot() {
        let m = admin("GET");
        assert_eq!(
            run(&m, "/api/admin/snapshot/n1"),
            (404, r#"{"error":"no such snapshot"}"#.into())
        );
        let m = admin("GET");
        *m.first.borrow_mut() = Some(rows(json!({ "id": "n1", "save": "BH1:x" })));
        assert_eq!(
            run(&m, "/api/admin/snapshot/n1"),
            (200, r#"{"id":"n1","save":"BH1:x"}"#.into())
        );
        assert_eq!(
            m.calls()[1..],
            [Call::First(Stmt {
                sql: sql::SNAPSHOT,
                params: vec![s("n1")]
            })]
        );
    }

    #[test]
    fn admin_unknown_routes() {
        for (method, path) in [
            ("POST", "overview"),
            ("HEAD", "overview"),
            ("GET", "overview/"),
            ("GET", "player/"),
            ("GET", "player/a b"),
            ("PUT", "player/p1"),
            ("DELETE", "snapshot/n1"),
            ("GET", &format!("player/{}", "x".repeat(65))),
            ("GET", ""),
        ] {
            let m = admin(method);
            assert_eq!(
                run(&m, &format!("/api/admin/{path}")),
                (404, r#"{"error":"not found"}"#.into()),
                "{method} {path}"
            );
            assert_eq!(m.calls().len(), 1);
        }
    }

    #[test]
    fn failures_answer_500_and_are_logged() {
        let m = Mock {
            db_throws: true,
            ..Mock::new("POST").body(&batch_body(json!([])))
        };
        assert_eq!(
            run(&m, "/api/ingest"),
            (500, r#"{"error":"server error"}"#.into())
        );
        assert_eq!(
            m.calls().last(),
            Some(&Call::Logged("Error: D1_ERROR".into()))
        );
        let m = Mock {
            admin_limit: Limit::Throw,
            ..admin("GET")
        };
        assert_eq!(
            run(&m, "/api/admin/overview"),
            (500, r#"{"error":"server error"}"#.into())
        );
        let m = Mock {
            body: Some(Err("TypeError: body used".into())),
            ..Mock::new("POST")
        };
        assert_eq!(
            run(&m, "/api/ingest"),
            (500, r#"{"error":"server error"}"#.into())
        );
    }
}
