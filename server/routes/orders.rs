//! Order page data, payment status polling and the tokenized access page/downloads.

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::{ApiError, ApiResult};
use crate::fulfillment::{SyncParams, sync_order_payment_status};
use crate::http::{get_cookie, private_json};
use crate::midtrans;
use crate::order_access::{load_order_access, resolve_access_asset};
use crate::order_token::{access_cookie_name, verify_access_token};
use crate::payment_methods::is_payment_method_code;
use crate::state::SharedState;
use crate::supabase::Key;
use crate::utils::{now_iso, num};

pub fn routes() -> Router<SharedState> {
    Router::new()
        .route("/orders/{order_number}", get(order_page))
        .route("/orders/{order_number}/status", get(order_status))
        .route("/access/{token}", get(access_page))
        .route("/access/{token}/download/{asset_id}", get(access_download))
}

const ORDER_PAGE_COLUMNS: &str = "order_number, midtrans_order_id, buyer_name, buyer_email, total_amount, subtotal_amount:subtotal, discount_amount, shipping_amount:shipping_cost, payment_status, payment_method, midtrans_redirect_url, payment_instructions, payment_expires_at, paid_at, created_at";

fn is_recent(iso: Option<&str>, window_ms: i64) -> bool {
    iso.and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
        .map(|t| (chrono::Utc::now() - t.with_timezone(&chrono::Utc)).num_milliseconds() < window_ms)
        .unwrap_or(false)
}

/// Only Midtrans-hosted HTTPS pages (legacy Snap orders) may be resumed.
fn sanitize_midtrans_redirect(url: Option<&str>) -> Option<String> {
    let parsed = url::Url::parse(url?).ok()?;
    let host = parsed.host_str()?;
    (parsed.scheme() == "https" && (host == "app.midtrans.com" || host == "app.sandbox.midtrans.com")).then(|| parsed.to_string())
}

/// Order page data (port of `src/app/orders/[orderNumber]/page.tsx`). Runs the live Midtrans
/// sync while the order is pending (skipped for ~10 s right after checkout).
async fn order_page(State(state): State<SharedState>, Path(order_number): Path<String>, headers: HeaderMap) -> ApiResult<Response> {
    let midtrans_ready = midtrans::is_configured();
    let mut order = Value::Null;
    let mut item = Value::Null;

    if let Some(db) = state.supa.as_ref().filter(|d| d.has_service_key()) {
        let (order_res, item_res) = tokio::join!(
            db.from("orders", Key::Service).select(ORDER_PAGE_COLUMNS).eq("order_number", &order_number).maybe_single().fetch(),
            db.from("order_items", Key::Service)
                .select("product_title, product_type, quantity, products(slug), orders!inner(order_number)")
                .eq("orders.order_number", &order_number)
                .eq("is_order_bump", false)
                .limit(1)
                .rows(),
        );
        order = order_res.unwrap_or(Value::Null);
        if let Some(first) = item_res.ok().and_then(|r| r.into_iter().next()) {
            let product = match &first["products"] {
                Value::Array(a) => a.first().cloned().unwrap_or(Value::Null),
                other => other.clone(),
            };
            item = json!({
                "product_title": first["product_title"],
                "product_type": first["product_type"],
                "quantity": first["quantity"],
                "product_slug": product.get("slug").cloned().unwrap_or(Value::Null),
            });
        }

        let fresh = order["payment_instructions"].is_object() && is_recent(order["created_at"].as_str(), 10_000);
        if order.is_object() && order["payment_status"].as_str() == Some("pending") && midtrans_ready && !fresh {
            let mid_id = order["midtrans_order_id"].as_str().filter(|s| !s.is_empty()).unwrap_or(&order_number).to_string();
            if let Some(live) = midtrans::get_transaction_status(&state.http, &mid_id).await {
                let synced = sync_order_payment_status(
                    &state,
                    SyncParams {
                        midtrans_order_id: &mid_id,
                        transaction_status: &live.transaction_status,
                        fraud_status: live.fraud_status.as_deref(),
                        payment_type: live.payment_type.as_deref(),
                        raw_payload: Some(live.raw.clone()),
                    },
                )
                .await;
                if let Some(status) = synced.status {
                    if status == "paid" && order["paid_at"].is_null() {
                        order["paid_at"] = json!(now_iso());
                    }
                    order["payment_status"] = json!(status);
                    if let Some(pt) = live.payment_type {
                        order["payment_method"] = json!(pt);
                    }
                }
            }
        }
    }

    let mut source = "db";
    if !order.is_object() {
        let live = if midtrans_ready { midtrans::get_transaction_status(&state.http, &order_number).await } else { None };
        let Some(live) = live else { return Err(ApiError::not_found("Pesanan tidak ditemukan.")) };
        source = "midtrans";
        let total = live.gross_amount.as_deref().and_then(|g| g.trim().parse::<f64>().ok()).map(|g| g.round() as i64).unwrap_or(0);
        order = json!({
            "order_number": order_number,
            "payment_status": midtrans::map_status(&live.transaction_status, live.fraud_status.as_deref()),
            "payment_method": live.payment_type,
            "total_amount": total,
            "subtotal_amount": null,
            "discount_amount": null,
            "shipping_amount": null,
            "buyer_name": null,
            "buyer_email": null,
            "created_at": null,
            "paid_at": null,
            "payment_instructions": null,
            "payment_expires_at": null,
        });
    }

    let status = order["payment_status"].as_str().unwrap_or("pending").to_string();
    let snap = sanitize_midtrans_redirect(order["midtrans_redirect_url"].as_str());

    // Instructions are only meaningful while the payment is pending
    let instructions_ok = status == "pending"
        && order["payment_instructions"]["method"].as_str().is_some_and(is_payment_method_code);
    if !instructions_ok {
        order["payment_instructions"] = Value::Null;
    }

    // Only the browser that placed the order holds this signed cookie (set by POST /checkout)
    let access_url = if status == "paid" {
        get_cookie(&headers, &access_cookie_name(&order_number))
            .filter(|t| verify_access_token(t).as_deref() == Some(order_number.as_str()))
            .map(|t| format!("/access/{}", urlencoding::encode(&t)))
    } else {
        None
    };

    if let Some(obj) = order.as_object_mut() {
        obj.remove("midtrans_order_id");
        obj.remove("midtrans_redirect_url");
        for k in ["total_amount", "subtotal_amount", "discount_amount", "shipping_amount"] {
            if let Some(v) = obj.get_mut(k).filter(|v| !v.is_null()) {
                *v = crate::utils::num_json(num(v));
            }
        }
    }

    Ok(private_json(&json!({
        "order": order,
        "item": item,
        "accessUrl": access_url,
        "snapRedirectUrl": snap,
        "source": source,
    })))
}

#[derive(Deserialize)]
struct StatusQuery {
    live: Option<String>,
}

/// Lightweight poll for the payment page. `?live=1` also asks Midtrans, so payments confirm
/// where the webhook can't reach (localhost).
async fn order_status(
    State(state): State<SharedState>,
    Path(order_number): Path<String>,
    Query(q): Query<StatusQuery>,
) -> ApiResult<Response> {
    let Some(db) = state.supa.as_ref().filter(|d| d.has_service_key()) else {
        return Ok(private_json(&json!({ "status": "pending" })));
    };
    let order = db
        .from("orders", Key::Service)
        .select("midtrans_order_id, payment_status")
        .eq("order_number", &order_number)
        .maybe_single()
        .fetch()
        .await
        .unwrap_or(Value::Null);
    if !order.is_object() {
        let mut res = ApiError::not_found("Order not found").into_response();
        res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
        return Ok(res);
    }
    let mut status = order["payment_status"].as_str().unwrap_or("pending").to_string();
    if status == "pending" && q.live.as_deref() == Some("1") && midtrans::is_configured() {
        let mid_id = order["midtrans_order_id"].as_str().unwrap_or_default().to_string();
        if let Some(live) = midtrans::get_transaction_status(&state.http, &mid_id).await {
            let synced = sync_order_payment_status(
                &state,
                SyncParams {
                    midtrans_order_id: &mid_id,
                    transaction_status: &live.transaction_status,
                    fraud_status: live.fraud_status.as_deref(),
                    payment_type: live.payment_type.as_deref(),
                    raw_payload: Some(live.raw.clone()),
                },
            )
            .await;
            if let Some(s) = synced.status {
                status = s;
            }
        }
    }
    Ok(private_json(&json!({ "status": status })))
}

/// Everything a paid order unlocks; 404 for a forged token or an unpaid order.
async fn access_page(State(state): State<SharedState>, Path(token): Path<String>) -> ApiResult<Response> {
    let data = load_order_access(&state, &token).await.ok_or_else(|| ApiError::not_found("Link akses tidak valid."))?;
    let mut res = private_json(&data);
    // The token is a credential: keep it out of Referer headers
    res.headers_mut().insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    Ok(res)
}

fn redirect_302(location: &str) -> Response {
    let mut res = StatusCode::FOUND.into_response();
    if let Ok(v) = HeaderValue::from_str(location) {
        res.headers_mut().insert(header::LOCATION, v);
    }
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
    res.headers_mut().insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    res
}

/// Download for buyers arriving from the access email (token proves the purchase).
async fn access_download(State(state): State<SharedState>, Path((token, asset_id)): Path<(String, String)>) -> ApiResult<Response> {
    let asset = resolve_access_asset(&state, &token, &asset_id)
        .await
        .ok_or_else(|| ApiError::new(StatusCode::FORBIDDEN, "Link akses tidak valid."))?;
    if asset.asset_type == "external_url"
        && let Some(url) = asset.external_url.as_deref()
    {
        return Ok(redirect_302(url));
    }
    let Some(path) = asset.storage_path.as_deref() else {
        return Err(ApiError::not_found("File belum diunggah oleh kreator."));
    };
    let db = state.supa.as_ref().ok_or_else(|| ApiError::unavailable("Storage tidak tersedia."))?;
    let signed = db
        .storage_signed_url("digital-assets", path, 300, true)
        .await
        .map_err(|_| ApiError::internal("Gagal membuat tautan unduhan."))?;
    Ok(redirect_302(&signed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snap_redirect_sanitizer() {
        assert_eq!(
            sanitize_midtrans_redirect(Some("https://app.sandbox.midtrans.com/snap/v2/vtweb/abc")).as_deref(),
            Some("https://app.sandbox.midtrans.com/snap/v2/vtweb/abc")
        );
        assert!(sanitize_midtrans_redirect(Some("http://app.midtrans.com/x")).is_none());
        assert!(sanitize_midtrans_redirect(Some("https://evil.com/app.midtrans.com")).is_none());
        assert!(sanitize_midtrans_redirect(None).is_none());
    }

    #[test]
    fn recent_window() {
        assert!(is_recent(Some(&now_iso()), 10_000));
        assert!(!is_recent(Some("2020-01-01T00:00:00+00:00"), 10_000));
        assert!(!is_recent(None, 10_000));
    }
}
