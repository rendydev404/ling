//! Which Midtrans channels are actually activated for the merchant
//! (port of `src/lib/payment-channels.ts`). Stored in `store_settings.payment_channels`:
//! `{ <method>: {active, checked_at, reason?}, _meta: {detected_at, detecting_since} }`.

use std::time::Duration;

use chrono::{DateTime, Utc};
use futures_util::future::join_all;
use serde_json::{Map, Value, json};

use crate::error::{ApiError, ApiResult};
use crate::midtrans;
use crate::payment_methods::is_payment_method_code;
use crate::state::SharedState;
use crate::supabase::Key;
use crate::utils::now_iso;

const CACHE_KEY: &str = "store:payment-channels";
const CACHE_TTL: Duration = Duration::from_secs(60);
const DETECT_LOCK_MS: i64 = 10 * 60_000;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChannelMap {
    /// method → `{active, checked_at, reason?}`
    pub channels: Map<String, Value>,
    pub detected_at: Option<String>,
    pub detecting_since: Option<String>,
}

impl ChannelMap {
    pub fn parse(raw: &Value) -> Self {
        let mut channels = Map::new();
        if let Some(obj) = raw.as_object() {
            for (k, v) in obj {
                if !is_payment_method_code(k) {
                    continue;
                }
                if let Some(active) = v.get("active").and_then(Value::as_bool) {
                    let checked = match v.get("checked_at") {
                        Some(Value::String(s)) => s.clone(),
                        Some(Value::Null) | None => String::new(),
                        Some(other) => other.to_string(),
                    };
                    let mut st = json!({ "active": active, "checked_at": checked });
                    if let Some(r) = v.get("reason").and_then(Value::as_str) {
                        st["reason"] = json!(r);
                    }
                    channels.insert(k.clone(), st);
                }
            }
        }
        let meta = raw.get("_meta");
        let meta_str = |k: &str| meta.and_then(|m| m.get(k)).and_then(Value::as_str).map(str::to_string);
        Self { channels, detected_at: meta_str("detected_at"), detecting_since: meta_str("detecting_since") }
    }

    pub fn serialize(&self) -> Value {
        let mut obj = self.channels.clone();
        obj.insert("_meta".into(), json!({ "detected_at": self.detected_at, "detecting_since": self.detecting_since }));
        Value::Object(obj)
    }

    /// Public shape (`PaymentChannelMap` in TS).
    pub fn to_json(&self) -> Value {
        json!({ "channels": self.channels, "detectedAt": self.detected_at, "detectingSince": self.detecting_since })
    }

    fn is_inactive(&self, method: &str) -> bool {
        self.channels.get(method).and_then(|c| c.get("active")).and_then(Value::as_bool) == Some(false)
    }
}

async fn fetch_direct(state: &SharedState) -> Option<ChannelMap> {
    let db = state.supa.as_ref()?;
    let row = db
        .from("store_settings", Key::Service)
        .select("payment_channels")
        .eq("singleton_key", "primary")
        .maybe_single()
        .fetch()
        .await
        .ok()?;
    Some(ChannelMap::parse(row.get("payment_channels").unwrap_or(&Value::Null)))
}

async fn get_map(state: &SharedState) -> Option<ChannelMap> {
    if let Some(v) = state.cache.get(CACHE_KEY) {
        return (!v.is_null()).then(|| ChannelMap::parse(&v));
    }
    let map = fetch_direct(state).await?;
    state.cache.set(CACHE_KEY, map.serialize(), CACHE_TTL);
    Some(map)
}

async fn write_map(state: &SharedState, map: &ChannelMap) {
    let Some(db) = state.supa.as_ref() else { return };
    let _ = db
        .from("store_settings", Key::Service)
        .eq("singleton_key", "primary")
        .update(json!({ "payment_channels": map.serialize() }))
        .await;
    state.cache.invalidate_prefix(CACHE_KEY);
}

/// `{ channels, detectedAt, detectingSince }`, or null when the DB/column is unavailable.
pub async fn get_channel_map(state: &SharedState) -> Value {
    get_map(state).await.map(|m| m.to_json()).unwrap_or(Value::Null)
}

/// Methods to offer at checkout: env allow-list minus channels Midtrans reported as inactive.
pub async fn get_active_payment_methods(state: &SharedState) -> Vec<String> {
    let configured = midtrans::enabled_payment_methods();
    match get_map(state).await {
        Some(map) => configured.into_iter().filter(|m| !map.is_inactive(m)).collect(),
        None => configured,
    }
}

fn should_detect(map: &ChannelMap, now: DateTime<Utc>) -> bool {
    if let Some(since) = map.detecting_since.as_deref().and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        && (now - since.with_timezone(&Utc)).num_milliseconds() < DETECT_LOCK_MS
    {
        return false;
    }
    map.detected_at.is_none()
}

/// True when no detection ran yet and none is in progress.
pub async fn should_auto_detect(state: &SharedState) -> bool {
    if !midtrans::is_configured() {
        return false;
    }
    match get_map(state).await {
        Some(map) => should_detect(&map, Utc::now()),
        None => false,
    }
}

/// Reactive learning: a real checkout was refused because the channel is not activated.
pub async fn mark_channel_inactive(state: &SharedState, method: &str, reason: &str) {
    let Some(mut map) = fetch_direct(state).await else { return };
    map.channels.insert(
        method.to_string(),
        json!({ "active": false, "checked_at": now_iso(), "reason": reason.chars().take(160).collect::<String>() }),
    );
    write_map(state, &map).await;
}

/// Probes every allowed method against Midtrans (batches of 3) and stores the result.
/// Returns `{ channels, detectedAt }`.
pub async fn detect_payment_channels(state: &SharedState) -> ApiResult<Value> {
    if !midtrans::is_configured() {
        return Err(ApiError::bad_request("MIDTRANS_SERVER_KEY belum diatur."));
    }
    let Some(current) = fetch_direct(state).await else {
        return Err(ApiError::internal("Gagal menyimpan hasil. Pastikan migrasi 0002 sudah dijalankan."));
    };
    write_map(state, &ChannelMap { detecting_since: Some(now_iso()), ..current.clone() }).await;

    let methods = midtrans::enabled_payment_methods();
    let mut results = Vec::with_capacity(methods.len());
    for batch in methods.chunks(3) {
        let out = join_all(batch.iter().map(|m| async move { (m.clone(), midtrans::probe_channel(&state.http, m).await) })).await;
        results.extend(out);
    }

    let now = now_iso();
    let mut next = ChannelMap { channels: current.channels, detected_at: Some(now.clone()), detecting_since: None };
    for (method, res) in results {
        // Keep previous knowledge on uncertain results
        let Some(active) = res.active else { continue };
        let mut st = json!({ "active": active, "checked_at": now });
        if let Some(r) = res.reason {
            st["reason"] = json!(r);
        }
        next.channels.insert(method, st);
    }
    write_map(state, &next).await;
    Ok(json!({ "channels": next.channels, "detectedAt": next.detected_at }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_serializes_round_trip() {
        let raw = json!({
            "qris": { "active": true, "checked_at": "2026-01-01T00:00:00.000Z" },
            "gopay": { "active": false, "checked_at": "2026-01-01T00:00:00.000Z", "reason": "not activated" },
            "bogus": { "active": false },
            "bca_va": { "checked_at": "x" },
            "_meta": { "detected_at": "2026-01-01T00:00:00.000Z", "detecting_since": null }
        });
        let map = ChannelMap::parse(&raw);
        assert_eq!(map.channels.len(), 2);
        assert!(map.is_inactive("gopay"));
        assert!(!map.is_inactive("qris"));
        assert!(!map.is_inactive("bca_va"));
        assert_eq!(map.detected_at.as_deref(), Some("2026-01-01T00:00:00.000Z"));
        assert_eq!(ChannelMap::parse(&map.serialize()), map);
        assert_eq!(ChannelMap::parse(&Value::Null), ChannelMap::default());
    }

    #[test]
    fn auto_detect_rules() {
        let now = Utc::now();
        assert!(should_detect(&ChannelMap::default(), now));
        let done = ChannelMap { detected_at: Some("2026-01-01T00:00:00.000Z".into()), ..Default::default() };
        assert!(!should_detect(&done, now));
        let running = ChannelMap { detecting_since: Some(now.to_rfc3339()), ..Default::default() };
        assert!(!should_detect(&running, now));
        let stale = ChannelMap { detecting_since: Some((now - chrono::Duration::minutes(11)).to_rfc3339()), ..Default::default() };
        assert!(should_detect(&stale, now));
    }
}
