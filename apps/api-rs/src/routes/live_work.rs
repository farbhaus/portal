
//! The FioTransfer machines keeping Portal's links in step on someone's own disk.
//!
//! `POST /api/live-work/heartbeat` is what FioTransfer sends after every check and once just after
//! it starts (the contract is FioTransfer's `core/src/portal/heartbeat.rs`): which machine it is,
//! its version and platform, and one lane per folder it actually made for a Portal link. Portal
//! keeps one row per machine (`fiotransfer_clients`, keyed by its `client_id`), overwritten by each
//! heartbeat, and answers `204`. `GET /api/live-work/clients` lists them, most recently seen first,
//! with each lane's Portal link; `DELETE /api/live-work/clients/{client_id}` forgets one.
//!
//! The heartbeat is telemetry: it moves no files and changes nothing else. Only the fields of the
//! contract are kept, and every string has a cap, so a misbehaving client can't fill the table.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::{DateTime, Utc};
use serde_json::{json, Map, Value};
use sqlx::Row;
use uuid::Uuid;

use crate::auth::Admin;
use crate::error::detail;
use crate::state::AppState;

/// A machine reports one lane per folder it keeps in step; far more than any real machine has.
const MAX_LANES: usize = 1000;
const MAX_NAME: usize = 255;
const MAX_SHORT: usize = 64;
/// Lane fields hold ids, folder names and absolute local paths.
const MAX_LANE_FIELD: usize = 4096;
const LANE_FIELDS: [&str; 6] = ["link_id", "project", "local", "direction", "folder_id", "path"];

#[derive(Debug, PartialEq)]
struct Heartbeat {
    client_id: Uuid,
    name: String,
    app_version: String,
    platform: String,
    lanes: Vec<Value>,
}

/// A string field of at most `max` characters; missing or null is empty.
fn text(obj: &Map<String, Value>, key: &str, max: usize, at: &str) -> Result<String, String> {
    let s = match obj.get(key) {
        None | Some(Value::Null) => "",
        Some(Value::String(s)) => s.as_str(),
        Some(_) => return Err(format!("{at}{key} must be a string")),
    };
    if s.chars().count() > max {
        return Err(format!("{at}{key} is longer than {max} characters"));
    }
    Ok(s.to_string())
}

fn parse(body: &Map<String, Value>) -> Result<Heartbeat, String> {
    let client_id = body
        .get("client_id")
        .and_then(Value::as_str)
        .and_then(|s| Uuid::parse_str(s.trim()).ok())
        .ok_or("client_id must be a UUID")?;
    let lanes = match body.get("lanes") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(a)) if a.len() <= MAX_LANES => a.clone(),
        Some(Value::Array(_)) => return Err(format!("lanes holds more than {MAX_LANES} entries")),
        Some(_) => return Err("lanes must be a list".into()),
    };
    let lanes = lanes
        .iter()
        .enumerate()
        .map(|(i, lane)| {
            let at = format!("lanes[{i}].");
            let obj = lane.as_object().ok_or(format!("lanes[{i}] must be an object"))?;
            let mut out = Map::new();
            for key in LANE_FIELDS {
                out.insert(key.into(), Value::String(text(obj, key, MAX_LANE_FIELD, &at)?));
            }
            Ok(Value::Object(out))
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(Heartbeat {
        client_id,
        name: text(body, "name", MAX_NAME, "")?,
        app_version: text(body, "app_version", MAX_SHORT, "")?,
        platform: text(body, "platform", MAX_SHORT, "")?,
        lanes,
    })
}

pub async fn heartbeat(State(state): State<AppState>, _: Admin, Json(body): Json<Map<String, Value>>) -> Response {
    let hb = match parse(&body) {
        Ok(hb) => hb,
        Err(e) => return detail(StatusCode::UNPROCESSABLE_ENTITY, &e),
    };
    let saved = sqlx::query(
        "INSERT INTO fiotransfer_clients (id, name, app_version, platform, lanes)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name, app_version = EXCLUDED.app_version,
             platform = EXCLUDED.platform, lanes = EXCLUDED.lanes, last_seen_at = now()",
    )
    .bind(hb.client_id)
    .bind(&hb.name)
    .bind(&hb.app_version)
    .bind(&hb.platform)
    .bind(Value::Array(hb.lanes))
    .execute(&state.db)
    .await;
    match saved {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => {
            tracing::warn!("live_work.heartbeat_failed: {e}");
            detail(StatusCode::INTERNAL_SERVER_ERROR, "Couldn't save the heartbeat")
        }
    }
}

/// FioTransfer checks Portal every 30 seconds; a machine that has missed four checks in a row is
/// shown as offline.
const ONLINE_WITHIN_SECONDS: i64 = 120;

/// The Portal link each lane names, by id: `{id, kind, name, state}`. A lane whose link has been
/// deleted (or whose id isn't one of Portal's) gets no entry.
async fn lane_links(state: &AppState, clients: &[sqlx::postgres::PgRow]) -> Map<String, Value> {
    let mut ids: Vec<Uuid> = clients
        .iter()
        .flat_map(|r| r.get::<Value, _>("lanes").as_array().cloned().unwrap_or_default())
        .filter_map(|lane| lane.get("link_id").and_then(Value::as_str).and_then(|s| Uuid::parse_str(s).ok()))
        .collect();
    ids.sort();
    ids.dedup();
    if ids.is_empty() {
        return Map::new();
    }
    let rows = sqlx::query("SELECT id, kind, name, revoked_at, expires_at FROM links WHERE id = ANY($1)")
        .bind(&ids)
        .fetch_all(&state.db)
        .await
        .unwrap_or_default();
    rows.iter()
        .map(|r| {
            let id = r.get::<Uuid, _>("id").to_string();
            let link = json!({
                "id": id,
                "kind": r.get::<String, _>("kind"),
                "name": r.get::<Option<String>, _>("name"),
                "state": crate::routes::upload_links::link_state(r.get("revoked_at"), r.get("expires_at")),
            });
            (id, link)
        })
        .collect()
}

pub async fn list_clients(State(state): State<AppState>, _: Admin) -> Response {
    let rows = sqlx::query(
        "SELECT id, name, app_version, platform, lanes, first_seen_at, last_seen_at,
                last_seen_at > now() - make_interval(secs => $1) AS online
           FROM fiotransfer_clients ORDER BY last_seen_at DESC",
    )
    .bind(ONLINE_WITHIN_SECONDS as f64)
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();
    let links = lane_links(&state, &rows).await;
    let out: Vec<Value> = rows
        .iter()
        .map(|r| {
            let lanes: Vec<Value> = r
                .get::<Value, _>("lanes")
                .as_array()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .map(|mut lane| {
                    let link = lane.get("link_id").and_then(Value::as_str).and_then(|id| links.get(id)).cloned();
                    if let Some(obj) = lane.as_object_mut() {
                        obj.insert("link".into(), link.unwrap_or(Value::Null));
                    }
                    lane
                })
                .collect();
            json!({
                "client_id": r.get::<Uuid, _>("id").to_string(),
                "name": r.get::<String, _>("name"),
                "app_version": r.get::<String, _>("app_version"),
                "platform": r.get::<String, _>("platform"),
                "online": r.get::<bool, _>("online"),
                "lanes": lanes,
                "first_seen_at": crate::pyfmt::iso(&r.get::<DateTime<Utc>, _>("first_seen_at")),
                "last_seen_at": crate::pyfmt::iso(&r.get::<DateTime<Utc>, _>("last_seen_at")),
            })
        })
        .collect();
    Json(Value::Array(out)).into_response()
}

/// Forget a machine. One that is still running comes back with its next heartbeat.
pub async fn forget_client(State(state): State<AppState>, admin: Admin, Path(client_id): Path<Uuid>) -> Response {
    let name: Option<String> = sqlx::query_scalar("DELETE FROM fiotransfer_clients WHERE id = $1 RETURNING name")
        .bind(client_id)
        .fetch_optional(&state.db)
        .await
        .ok()
        .flatten();
    let Some(name) = name else {
        return detail(StatusCode::NOT_FOUND, "That machine isn't listed");
    };
    let _ = sqlx::query("INSERT INTO audit_log (user_id, action, detail) VALUES ($1,'fiotransfer_client.forgotten',$2)")
        .bind(admin.id)
        .bind(json!({ "client_id": client_id.to_string(), "name": name }))
        .execute(&state.db)
        .await;
    StatusCode::NO_CONTENT.into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(v: Value) -> Map<String, Value> {
        v.as_object().cloned().expect("object")
    }

    /// The payload FioTransfer's own docs give as the contract.
    #[test]
    fn reads_fiotransfers_payload() {
        let hb = parse(&body(json!({
            "client_id": "0f0c1c1e-2b3a-4c5d-8e9f-0a1b2c3d4e5f", "name": "studio-mac",
            "app_version": "2.1.0", "platform": "macos-aarch64",
            "lanes": [{"link_id": "L1", "project": "ACME_SPOT", "local": "MEDIA_IN", "direction": "download",
                       "folder_id": "F1", "path": "/Users/you/Downloads/ACME_SPOT/MEDIA_IN"}]
        })))
        .unwrap();
        assert_eq!(hb.client_id.to_string(), "0f0c1c1e-2b3a-4c5d-8e9f-0a1b2c3d4e5f");
        assert_eq!((hb.name.as_str(), hb.app_version.as_str(), hb.platform.as_str()), ("studio-mac", "2.1.0", "macos-aarch64"));
        assert_eq!(hb.lanes, vec![json!({"link_id": "L1", "project": "ACME_SPOT", "local": "MEDIA_IN",
            "direction": "download", "folder_id": "F1", "path": "/Users/you/Downloads/ACME_SPOT/MEDIA_IN"})]);
    }

    #[test]
    fn no_lanes_is_a_normal_heartbeat() {
        let id = "0f0c1c1e-2b3a-4c5d-8e9f-0a1b2c3d4e5f";
        assert!(parse(&body(json!({"client_id": id}))).unwrap().lanes.is_empty());
        assert!(parse(&body(json!({"client_id": id, "lanes": []}))).unwrap().lanes.is_empty());
    }

    #[test]
    fn keeps_only_the_lane_fields_of_the_contract() {
        let hb = parse(&body(json!({
            "client_id": "0f0c1c1e-2b3a-4c5d-8e9f-0a1b2c3d4e5f",
            "lanes": [{"link_id": "L1", "extra": "x".repeat(10_000)}]
        })))
        .unwrap();
        assert_eq!(hb.lanes, vec![json!({"link_id": "L1", "project": "", "local": "", "direction": "",
            "folder_id": "", "path": ""})]);
    }

    #[test]
    fn refuses_what_is_not_a_heartbeat() {
        let id = "0f0c1c1e-2b3a-4c5d-8e9f-0a1b2c3d4e5f";
        assert_eq!(parse(&body(json!({}))).unwrap_err(), "client_id must be a UUID");
        assert_eq!(parse(&body(json!({"client_id": "studio-mac"}))).unwrap_err(), "client_id must be a UUID");
        assert_eq!(parse(&body(json!({"client_id": id, "name": 7}))).unwrap_err(), "name must be a string");
        assert_eq!(parse(&body(json!({"client_id": id, "lanes": {}}))).unwrap_err(), "lanes must be a list");
        assert_eq!(parse(&body(json!({"client_id": id, "lanes": ["L1"]}))).unwrap_err(), "lanes[0] must be an object");
        assert_eq!(
            parse(&body(json!({"client_id": id, "lanes": [{"path": 1}]}))).unwrap_err(),
            "lanes[0].path must be a string"
        );
        assert!(parse(&body(json!({"client_id": id, "platform": "x".repeat(65)}))).is_err());
        let many: Vec<Value> = (0..=MAX_LANES).map(|_| json!({})).collect();
        assert!(parse(&body(json!({"client_id": id, "lanes": many}))).is_err());
    }
}
