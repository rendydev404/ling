//! Public storefront reads and small public writes: storefront bundle, product page, checkout
//! config, current user, analytics beacon, voucher check and appointment slots.

use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
use bytes::Bytes;
use chrono::Datelike;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::auth::{AuthUser, is_admin_profile, load_profile};
use crate::checkout_engine::{VOUCHER_COLUMNS, Voucher, calculate_voucher_discount, generate_appointment_slots, validate_voucher_eligibility};
use crate::error::{ApiError, ApiResult};
use crate::http::{cdn_json, private_json};
use crate::state::SharedState;
use crate::supabase::Key;
use crate::utils::{num, num_json, run_after};
use crate::{payment_channels, storefront};

pub fn routes() -> Router<SharedState> {
    Router::new()
        .route("/storefront", get(storefront_bundle))
        .route("/products/{slug}", get(product_page))
        .route("/checkout-config/{slug}", get(checkout_config))
        .route("/me", get(me))
        .route("/analytics/track", post(track))
        .route("/vouchers/validate", post(validate_voucher))
        .route("/appointments/{product_id}/slots", get(appointment_slots))
}

/// Vercel's per-request runtime state, when the entrypoint injects it (enables `waitUntil`).
pub type WaitUntil = Option<Extension<vercel_runtime::AppState>>;

async fn storefront_bundle(State(state): State<SharedState>) -> ApiResult<Response> {
    let bundle = storefront::get_storefront_bundle(&state).await?;
    Ok(cdn_json(&bundle, 60))
}

fn is_published(bundle: &Value) -> bool {
    bundle["product"].is_object() && bundle["product"]["status"].as_str().is_none_or(|s| s == "published")
}

async fn product_page(State(state): State<SharedState>, Path(slug): Path<String>) -> ApiResult<Response> {
    let bundle = storefront::get_product_by_slug(&state, &slug).await?;
    if !is_published(&bundle) {
        return Err(ApiError::not_found("Produk tidak ditemukan."));
    }
    Ok(cdn_json(&bundle, 60))
}

/// Product bundle + the payment methods to offer. Kicks off channel auto-detection after the
/// response the first time Midtrans keys are present (old `after()` in the checkout page).
async fn checkout_config(
    State(state): State<SharedState>,
    wait: WaitUntil,
    Path(slug): Path<String>,
) -> ApiResult<Response> {
    let (bundle, methods, auto_detect) = tokio::join!(
        storefront::get_product_by_slug(&state, &slug),
        payment_channels::get_active_payment_methods(&state),
        payment_channels::should_auto_detect(&state),
    );
    let mut bundle = bundle?;
    if !is_published(&bundle) {
        return Err(ApiError::not_found("Produk tidak ditemukan."));
    }
    if auto_detect {
        let st = state.clone();
        run_after(wait.as_ref().map(|e| &e.0), async move {
            if let Err(e) = payment_channels::detect_payment_channels(&st).await {
                eprintln!("[checkout-config] deteksi channel gagal: {}", e.message);
            }
        });
    }
    bundle["enabledPaymentMethods"] = json!(methods);
    Ok(private_json(&bundle))
}

async fn me(State(state): State<SharedState>, user: AuthUser) -> Response {
    let profile = load_profile(&state, &user).await;
    let is_admin = is_admin_profile(&user, &profile);
    private_json(&json!({
        "user": { "id": user.id, "email": user.email },
        "profile": profile,
        "isAdmin": is_admin,
    }))
}

fn is_uuid(s: &str) -> bool {
    s.len() == 36 && uuid::Uuid::parse_str(s).is_ok()
}

/// `null`/missing → Ok(None); a string passing `check` → Ok(Some); anything else → Err.
fn opt_str_field(body: &Value, key: &str, check: impl Fn(&str) -> bool) -> Result<Option<String>, ()> {
    match body.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if check(s) => Ok(Some(s.clone())),
        _ => Err(()),
    }
}

fn parse_track(body: &Value) -> Result<Value, ()> {
    let event_type = body.get("event_type").and_then(Value::as_str).ok_or(())?;
    if !matches!(event_type, "page_view" | "product_view" | "link_click" | "checkout_start") {
        return Err(());
    }
    let product_id = opt_str_field(body, "product_id", is_uuid)?;
    let block_id = opt_str_field(body, "block_id", is_uuid)?;
    let referrer = opt_str_field(body, "referrer", |s| s.encode_utf16().count() <= 400)?;
    Ok(json!({ "event_type": event_type, "product_id": product_id, "block_id": block_id, "referrer": referrer }))
}

/// Analytics beacon: validates, answers immediately and inserts after the response.
async fn track(State(state): State<SharedState>, wait: WaitUntil, body: Bytes) -> Response {
    if !state.supa.as_ref().is_some_and(|d| d.has_service_key()) {
        return private_json(&json!({ "ok": true, "simulated": true }));
    }
    let Ok(parsed) = serde_json::from_slice::<Value>(&body) else {
        return private_json(&json!({ "ok": true }));
    };
    let Ok(payload) = parse_track(&parsed) else {
        return (axum::http::StatusCode::BAD_REQUEST, private_json(&json!({ "ok": false }))).into_response();
    };
    let st = state.clone();
    run_after(wait.as_ref().map(|e| &e.0), async move {
        if let Some(db) = st.supa.as_ref() {
            let _ = db.from("analytics_events", Key::Service).insert(payload).await;
        }
    });
    private_json(&json!({ "ok": true }))
}

struct VoucherInput {
    code: String,
    subtotal: f64,
    product_id: String,
}

fn parse_voucher_input(body: &Value) -> Option<VoucherInput> {
    let code = body.get("code")?.as_str()?;
    let len = code.encode_utf16().count();
    if !(1..=40).contains(&len) {
        return None;
    }
    let subtotal = body.get("subtotal")?.as_f64().filter(|n| *n >= 0.0)?;
    let product_id = body.get("productId")?.as_str().filter(|s| !s.is_empty())?;
    Some(VoucherInput { code: code.to_string(), subtotal, product_id: product_id.to_string() })
}

async fn validate_voucher(State(state): State<SharedState>, body: Bytes) -> ApiResult<Response> {
    let input = serde_json::from_slice::<Value>(&body)
        .ok()
        .as_ref()
        .and_then(parse_voucher_input)
        .ok_or_else(|| ApiError::bad_request("Input kupon tidak valid"))?;
    let db = state
        .supa
        .as_ref()
        .filter(|d| d.has_service_key())
        .ok_or_else(|| ApiError::unavailable("Database belum terhubung."))?;

    let code = input.code.trim().to_uppercase();
    let row = db
        .from("vouchers", Key::Service)
        .select(VOUCHER_COLUMNS)
        .ieq("code", &code)
        .limit(1)
        .maybe_single()
        .fetch()
        .await
        .unwrap_or(Value::Null);
    let voucher = Voucher::from_row(&row).ok_or_else(|| ApiError::not_found("Kode voucher tidak ditemukan."))?;
    validate_voucher_eligibility(&voucher, input.subtotal, &input.product_id, chrono::Utc::now()).map_err(ApiError::bad_request)?;

    Ok(private_json(&json!({
        "valid": true,
        "code": voucher.code,
        "discountAmount": num_json(calculate_voucher_discount(&voucher, input.subtotal)),
    })))
}

#[derive(Deserialize)]
struct SlotsQuery {
    date: Option<String>,
}

fn is_iso_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

async fn appointment_slots(
    State(state): State<SharedState>,
    Path(product_id): Path<String>,
    Query(q): Query<SlotsQuery>,
) -> ApiResult<Response> {
    let date = q.date.unwrap_or_default();
    if !is_iso_date(&date) {
        return Err(ApiError::bad_request("Format tanggal harus YYYY-MM-DD"));
    }
    let empty = || private_json(&json!({ "slots": [] }));
    let Some(db) = state.supa.as_ref().filter(|d| d.has_service_key()) else { return Ok(empty()) };
    let Ok(day) = chrono::NaiveDate::parse_from_str(&date, "%Y-%m-%d") else { return Ok(empty()) };
    let day_of_week = day.weekday().num_days_from_sunday();

    let (product, avail, bookings) = tokio::join!(
        db.from("products", Key::Service).select("id, metadata").eq("id", &product_id).maybe_single().fetch(),
        db.from("appointment_availability", Key::Service)
            .select("start_time, end_time, is_active")
            .eq("product_id", &product_id)
            .eq("day_of_week", day_of_week)
            .eq("is_active", true)
            .limit(1)
            .maybe_single()
            .fetch(),
        db.from("appointment_bookings", Key::Service)
            .select("start_time")
            .eq("product_id", &product_id)
            .eq("booking_date", &date)
            .in_list("status", &["pending_payment", "confirmed"])
            .rows(),
    );
    let Ok(avail) = avail else { return Ok(empty()) };
    if !avail.is_object() {
        return Ok(empty());
    }
    let meta = product.ok().map(|p| p["metadata"].clone()).unwrap_or(Value::Null);
    let duration = meta.get("duration_minutes").filter(|v| !v.is_null()).map(num).unwrap_or(60.0) as i64;
    let buffer = meta.get("buffer_minutes").filter(|v| !v.is_null()).map(num).unwrap_or(15.0) as i64;
    let booked: Vec<String> =
        bookings.unwrap_or_default().iter().filter_map(|b| b["start_time"].as_str().map(str::to_string)).collect();

    let slots = generate_appointment_slots(
        avail["start_time"].as_str().unwrap_or("00:00"),
        avail["end_time"].as_str().unwrap_or("00:00"),
        duration,
        buffer,
        &booked,
    );
    Ok(private_json(&json!({ "slots": slots })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_validation() {
        let ok = parse_track(&json!({ "event_type": "page_view", "referrer": "https://x" })).unwrap();
        assert_eq!(ok["product_id"], Value::Null);
        assert!(parse_track(&json!({ "event_type": "purchase" })).is_err());
        assert!(parse_track(&json!({ "event_type": "link_click", "block_id": "not-a-uuid" })).is_err());
        assert!(parse_track(&json!({ "event_type": "link_click", "block_id": "3f2b8c1e-4a5d-4e6f-8a9b-0c1d2e3f4a5b" })).is_ok());
        assert!(parse_track(&json!({ "event_type": "page_view", "referrer": "x".repeat(401) })).is_err());
    }

    #[test]
    fn voucher_input_validation() {
        assert!(parse_voucher_input(&json!({ "code": "HEMAT", "subtotal": 1000, "productId": "p" })).is_some());
        assert!(parse_voucher_input(&json!({ "code": "", "subtotal": 1000, "productId": "p" })).is_none());
        assert!(parse_voucher_input(&json!({ "code": "A", "subtotal": -1, "productId": "p" })).is_none());
        assert!(parse_voucher_input(&json!({ "code": "A", "subtotal": "1000", "productId": "p" })).is_none());
    }

    #[test]
    fn date_format() {
        assert!(is_iso_date("2026-12-01"));
        assert!(!is_iso_date("2026-1-01"));
        assert!(!is_iso_date("2026/12/01"));
    }

    #[test]
    fn published_check() {
        assert!(is_published(&json!({ "product": { "status": "published" } })));
        assert!(!is_published(&json!({ "product": { "status": "draft" } })));
        assert!(!is_published(&json!({ "product": null })));
    }
}
