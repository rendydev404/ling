//! GET /cron/keepalive — keeps the Supabase project awake (Vercel Cron, `Bearer CRON_SECRET`).

use std::time::Instant;

use axum::Router;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use serde_json::{Value, json};
use subtle::ConstantTimeEq;

use crate::error::ApiError;
use crate::http::private_json;
use crate::state::SharedState;
use crate::supabase::Key;
use crate::utils::{now_iso, num};

pub fn routes() -> Router<SharedState> {
    Router::new().route("/cron/keepalive", get(keepalive))
}

fn authorized(headers: &HeaderMap, secret: Option<&str>) -> bool {
    let Some(secret) = secret.map(str::trim).filter(|s| !s.is_empty()) else { return true };
    let given = headers.get("authorization").and_then(|h| h.to_str().ok()).unwrap_or("");
    let expected = format!("Bearer {secret}");
    given.len() == expected.len() && bool::from(given.as_bytes().ct_eq(expected.as_bytes()))
}

async fn keepalive(State(state): State<SharedState>, headers: HeaderMap) -> Response {
    if !authorized(&headers, state.cfg.cron_secret.as_deref()) {
        return ApiError::unauthorized().into_response();
    }
    let Some(db) = state.supa.as_ref() else {
        return (StatusCode::SERVICE_UNAVAILABLE, private_json(&json!({ "ok": false, "error": "Supabase is not configured" })))
            .into_response();
    };
    let started = Instant::now();

    if db.has_service_key() {
        let existing = db
            .from("keepalive_heartbeats", Key::Service)
            .select("ping_count")
            .eq("key", "primary")
            .maybe_single()
            .fetch()
            .await
            .unwrap_or(Value::Null);
        let next = num(&existing["ping_count"]) as i64 + 1;
        let upsert = db
            .from("keepalive_heartbeats", Key::Service)
            .upsert(
                json!({ "key": "primary", "source": "api-cron-keepalive", "ping_count": next, "last_ping_at": now_iso() }),
                "key",
                false,
            )
            .await;
        if upsert.is_ok() {
            return private_json(&json!({
                "ok": true,
                "mode": "database-heartbeat",
                "pingCount": next,
                "latencyMs": started.elapsed().as_millis() as u64,
                "timestamp": now_iso(),
            }));
        }
    }

    // Fallback read when the service role or heartbeat table isn't available
    let read = db.from("store_settings", Key::Anon).select("singleton_key").eq("singleton_key", "primary").limit(1).rows().await;
    private_json(&json!({
        "ok": true,
        "mode": if read.is_err() { "connection-ping" } else { "store-settings-read" },
        "latencyMs": started.elapsed().as_millis() as u64,
        "timestamp": now_iso(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cron_auth() {
        let mut h = HeaderMap::new();
        assert!(authorized(&h, None));
        assert!(!authorized(&h, Some("s3cret")));
        h.insert("authorization", "Bearer s3cret".parse().unwrap());
        assert!(authorized(&h, Some("s3cret")));
        assert!(!authorized(&h, Some("other")));
    }
}
