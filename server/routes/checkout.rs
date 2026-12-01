//! POST /checkout (create order + Midtrans Core API charge) and POST /webhooks/midtrans.

use axum::Router;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use bytes::Bytes;
use serde_json::{Map, Value, json};

use crate::auth::MaybeUser;
use crate::checkout_engine::{PriceInput, PriceProduct, VOUCHER_COLUMNS, Voucher, calculate_checkout_pricing};
use crate::error::{ApiError, ApiResult};
use crate::fulfillment::{SyncParams, sync_order_payment_status};
use crate::http::{CookieOpts, get_cookie, private_json, set_cookie};
use crate::midtrans::{self, ChargeItem, ChargePayload, NotificationSignature};
use crate::order_token::{access_cookie_name, create_access_token};
use crate::payment_methods::{is_payment_method_code, label};
use crate::state::SharedState;
use crate::supabase::Key;
use crate::utils::{generate_order_number, normalize_phone_id, num, num_json};
use crate::{payment_channels, storefront};

pub fn routes() -> Router<SharedState> {
    Router::new().route("/checkout", post(checkout)).route("/webhooks/midtrans", post(midtrans_webhook))
}

#[derive(Debug, Clone, Default)]
struct ShippingAddress {
    recipient: String,
    province: String,
    city: String,
    address: String,
    postal_code: String,
}

#[derive(Debug, Clone, Default)]
struct CheckoutInput {
    product_slug: String,
    buyer_name: String,
    buyer_email: String,
    buyer_phone: String,
    quantity: f64,
    variant_id: Option<String>,
    custom_amount: Option<f64>,
    include_order_bump: bool,
    voucher_code: Option<String>,
    shipping_courier_code: Option<String>,
    shipping_address: Option<ShippingAddress>,
    booking_date: Option<String>,
    booking_start_time: Option<String>,
    booking_end_time: Option<String>,
    donation_anonymous: Option<bool>,
    buyer_note: Option<String>,
    payment_method: Option<String>,
}

fn len16(s: &str) -> usize {
    s.encode_utf16().count()
}

/// Zod's email rule (no leading dot, no "..", TLD of 2+ letters).
fn is_email(s: &str) -> bool {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let re = RE.get_or_init(|| {
        regex::Regex::new(r"(?i)^[A-Z0-9_'+\-.]*[A-Z0-9_+\-]@([A-Z0-9][A-Z0-9\-]*\.)+[A-Z]{2,}$").expect("regex")
    });
    !s.starts_with('.') && !s.contains("..") && re.is_match(s)
}

fn req_str(b: &Value, k: &str, min: usize, max: usize) -> Result<String, ()> {
    let s = b.get(k).and_then(Value::as_str).ok_or(())?;
    let n = len16(s);
    if n < min || n > max { Err(()) } else { Ok(s.to_string()) }
}

fn opt_str(b: &Value, k: &str, max: usize) -> Result<Option<String>, ()> {
    match b.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if len16(s) <= max => Ok(Some(s.clone())),
        _ => Err(()),
    }
}

fn opt_bool(b: &Value, k: &str) -> Result<Option<bool>, ()> {
    match b.get(k) {
        None => Ok(None),
        Some(Value::Bool(x)) => Ok(Some(*x)),
        _ => Err(()),
    }
}

/// Port of the zod `checkoutSchema`.
fn parse_checkout(b: &Value) -> Result<CheckoutInput, ()> {
    if !b.is_object() {
        return Err(());
    }
    let buyer_email = b.get("buyerEmail").and_then(Value::as_str).filter(|s| is_email(s)).ok_or(())?.to_string();
    let quantity = match b.get("quantity") {
        None => 1.0,
        Some(Value::Number(n)) => {
            let q = n.as_f64().ok_or(())?;
            if q.fract() != 0.0 || !(1.0..=50.0).contains(&q) {
                return Err(());
            }
            q
        }
        _ => return Err(()),
    };
    let custom_amount = match b.get("customAmount") {
        None | Some(Value::Null) => None,
        Some(Value::Number(n)) => Some(n.as_f64().filter(|x| *x >= 0.0).ok_or(())?),
        _ => return Err(()),
    };
    let shipping_address = match b.get("shippingAddress") {
        None | Some(Value::Null) => None,
        Some(a @ Value::Object(_)) => Some(ShippingAddress {
            recipient: req_str(a, "recipient", 2, usize::MAX)?,
            province: req_str(a, "province", 2, usize::MAX)?,
            city: req_str(a, "city", 2, usize::MAX)?,
            address: req_str(a, "address", 5, usize::MAX)?,
            postal_code: req_str(a, "postalCode", 3, usize::MAX)?,
        }),
        _ => return Err(()),
    };
    let payment_method = match b.get("paymentMethod") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if is_payment_method_code(s) => Some(s.clone()),
        _ => return Err(()),
    };
    Ok(CheckoutInput {
        product_slug: req_str(b, "productSlug", 1, usize::MAX)?,
        buyer_name: req_str(b, "buyerName", 2, 120)?,
        buyer_email,
        buyer_phone: req_str(b, "buyerPhone", 8, 25)?,
        quantity,
        variant_id: opt_str(b, "variantId", usize::MAX)?,
        custom_amount,
        include_order_bump: opt_bool(b, "includeOrderBump")?.unwrap_or(false),
        voucher_code: opt_str(b, "voucherCode", 40)?,
        shipping_courier_code: opt_str(b, "shippingCourierCode", usize::MAX)?,
        shipping_address,
        booking_date: opt_str(b, "bookingDate", usize::MAX)?,
        booking_start_time: opt_str(b, "bookingStartTime", usize::MAX)?,
        booking_end_time: opt_str(b, "bookingEndTime", usize::MAX)?,
        donation_anonymous: opt_bool(b, "donationAnonymous")?,
        buyer_note: opt_str(b, "buyerNote", 500)?,
        payment_method,
    })
}

const PRODUCT_COLUMNS: &str = "id, slug, type, title, price, is_pay_what_you_want, min_price, stock_quantity, order_bump_product_id, order_bump_price, affiliate_enabled, affiliate_commission_pct, metadata";

fn non_empty(s: &Option<String>) -> Option<&str> {
    s.as_deref().filter(|x| !x.is_empty())
}

/// Lets this browser open the access page from the order page right after paying.
fn with_access_cookie(body: Value, order_number: &str) -> Response {
    let mut res = private_json(&body);
    if let Some(token) = create_access_token(order_number) {
        res.headers_mut().append(header::SET_COOKIE, set_cookie(&access_cookie_name(order_number), &token, CookieOpts::default()));
    }
    res
}

async fn checkout(State(state): State<SharedState>, MaybeUser(user): MaybeUser, headers: HeaderMap, body: Bytes) -> ApiResult<Response> {
    let input = serde_json::from_slice::<Value>(&body)
        .ok()
        .and_then(|b| parse_checkout(&b).ok())
        .ok_or_else(|| ApiError::bad_request("Data checkout belum lengkap atau tidak valid."))?;
    let Some(db) = state.supa.as_ref() else { return Err(ApiError::unavailable("Database belum dikonfigurasi.")) };
    if !db.has_service_key() {
        return Err(ApiError::unavailable("SUPABASE_SERVICE_ROLE_KEY belum dikonfigurasi."));
    }

    let order_number = generate_order_number();
    let app_url = state.cfg.app_url.clone();
    let ref_code = get_cookie(&headers, "ling_ref").filter(|s| !s.trim().is_empty());
    let voucher_code = non_empty(&input.voucher_code).map(|c| c.trim().to_uppercase());

    // All upfront lookups in one parallel round-trip
    let product_q = db
        .from("products", Key::Service)
        .select(PRODUCT_COLUMNS)
        .eq("slug", &input.product_slug)
        .eq("status", "published")
        .maybe_single()
        .fetch();
    let voucher_q = async {
        let Some(code) = voucher_code.as_deref() else { return Value::Null };
        db.from("vouchers", Key::Service)
            .select(VOUCHER_COLUMNS)
            .ieq("code", code)
            .limit(1)
            .maybe_single()
            .fetch()
            .await
            .unwrap_or(Value::Null)
    };
    let affiliate_q = async {
        let Some(code) = ref_code.as_deref() else { return Value::Null };
        db.from("affiliates", Key::Service)
            .select("id")
            .ieq("referral_code", code.trim())
            .eq("status", "active")
            .limit(1)
            .maybe_single()
            .fetch()
            .await
            .unwrap_or(Value::Null)
    };
    let (product_res, settings, active_methods, voucher_row, affiliate_row) = tokio::join!(
        product_q,
        storefront::get_store_settings(&state),
        payment_channels::get_active_payment_methods(&state),
        voucher_q,
        affiliate_q,
    );

    let product = match product_res {
        Err(e) if e.is("PGRST205") => return Err(ApiError::unavailable("Skema tabel database belum dimigrasi di Supabase.")),
        Ok(p) if p.is_object() => p,
        _ => return Err(ApiError::not_found("Produk tidak ditemukan.")),
    };
    let (settings, _) = settings?;
    let product_type = product["type"].as_str().unwrap_or_default().to_string();
    let product_id = product["id"].as_str().unwrap_or_default().to_string();
    let product_title = product["title"].as_str().unwrap_or_default().to_string();
    let booking_date = non_empty(&input.booking_date).map(str::to_string);
    let booking_start = non_empty(&input.booking_start_time).map(str::to_string);

    if product_type == "appointment" && (booking_date.is_none() || booking_start.is_none()) {
        return Err(ApiError::bad_request("Silakan pilih tanggal dan jam konsultasi terlebih dahulu."));
    }
    if product_type == "physical" && input.shipping_address.is_none() {
        return Err(ApiError::bad_request("Alamat pengiriman wajib diisi untuk produk fisik."));
    }

    let variant_id = non_empty(&input.variant_id).map(str::to_string);
    let bump_id = product["order_bump_product_id"].as_str().filter(|s| !s.is_empty()).map(str::to_string);
    let want_bump = input.include_order_bump && bump_id.is_some();
    let variant_q = async {
        let Some(vid) = variant_id.as_deref() else { return Value::Null };
        db.from("product_variants", Key::Service)
            .select("id, name, price_override, stock_quantity")
            .eq("id", vid)
            .eq("product_id", &product_id)
            .maybe_single()
            .fetch()
            .await
            .unwrap_or(Value::Null)
    };
    let bump_q = async {
        let (true, Some(bid)) = (want_bump, bump_id.as_deref()) else { return Value::Null };
        db.from("products", Key::Service)
            .select("id, title, type, price")
            .eq("id", bid)
            .eq("status", "published")
            .maybe_single()
            .fetch()
            .await
            .unwrap_or(Value::Null)
    };
    let (variant, bump) = tokio::join!(variant_q, bump_q);
    let variant = variant.is_object().then_some(variant);
    let bump = bump.is_object().then_some(bump);
    let voucher = Voucher::from_row(&voucher_row);

    let shipping_options = settings["shipping_options"].as_array().cloned().unwrap_or_default();
    let courier = input
        .shipping_courier_code
        .as_deref()
        .and_then(|code| shipping_options.iter().find(|o| o["code"].as_str() == Some(code)).cloned());

    let price_product = PriceProduct::from_row(&product);
    let pricing = calculate_checkout_pricing(&PriceInput {
        product: &price_product,
        variant_price_override: variant.as_ref().map(|v| crate::utils::opt_num(&v["price_override"])),
        quantity: input.quantity,
        custom_amount: input.custom_amount,
        include_order_bump: input.include_order_bump && bump.is_some(),
        order_bump_product_price: bump.as_ref().map(|b| num(&b["price"])),
        voucher: voucher.as_ref(),
        shipping_cost: courier.as_ref().map(|c| num(&c["cost"])).unwrap_or(0.0),
        now: chrono::Utc::now(),
    });

    let payment_method = input.payment_method.clone();
    if pricing.total_amount > 0.0 && !payment_method.as_ref().is_some_and(|m| active_methods.contains(m)) {
        return Err(ApiError::bad_request("Silakan pilih metode pembayaran yang tersedia."));
    }

    let affiliate_id = if product["affiliate_enabled"].as_bool().unwrap_or(false) {
        affiliate_row.get("id").cloned().unwrap_or(Value::Null)
    } else {
        Value::Null
    };
    let applied_voucher = voucher.as_ref().filter(|_| pricing.discount_amount > 0.0);
    let buyer_name = input.buyer_name.trim().to_string();
    let buyer_email = input.buyer_email.trim().to_lowercase();
    let buyer_phone = normalize_phone_id(&input.buyer_phone);
    let shipping_address = input.shipping_address.as_ref().map(|a| {
        json!({ "recipient": a.recipient, "province": a.province, "city": a.city, "address": a.address, "postalCode": a.postal_code })
    });
    let courier_name = courier.as_ref().and_then(|c| c["name"].as_str()).map(str::to_string);
    let is_free = pricing.total_amount == 0.0;

    let order_rows = db
        .from("orders", Key::Service)
        .select("id, order_number")
        .insert(json!({
            "order_number": order_number,
            "midtrans_order_id": order_number,
            "buyer_user_id": user.as_ref().map(|u| u.id.clone()),
            "buyer_name": buyer_name,
            "buyer_email": buyer_email,
            "buyer_phone": buyer_phone,
            "voucher_id": applied_voucher.map(|v| v.id.clone()),
            "voucher_code": applied_voucher.map(|v| v.code.clone()),
            "affiliate_id": affiliate_id,
            "subtotal": num_json(pricing.subtotal),
            "discount_amount": num_json(pricing.discount_amount),
            "shipping_cost": num_json(pricing.shipping_cost),
            "total_amount": num_json(pricing.total_amount),
            // Free orders are settled below through the same fulfillment path
            "payment_status": "pending",
            "shipping_address": shipping_address,
            "shipping_courier": courier_name,
            "shipping_status": if product_type == "physical" { "processing" } else { "not_applicable" },
            "buyer_note": input.buyer_note,
            "payment_method": if is_free { Some("free") } else { None },
        }))
        .await
        .map_err(|e| ApiError::internal(if e.message.is_empty() { "Gagal membuat pesanan.".to_string() } else { e.message }))?;
    let order = match order_rows {
        Value::Array(mut a) if !a.is_empty() => a.swap_remove(0),
        Value::Object(o) => Value::Object(o),
        _ => return Err(ApiError::internal("Gagal membuat pesanan.")),
    };
    let order_id = order["id"].as_str().unwrap_or_default().to_string();

    let mut items = vec![json!({
        "order_id": order_id,
        "product_id": product_id,
        "variant_id": variant.as_ref().map(|v| v["id"].clone()),
        "product_title": match variant.as_ref().and_then(|v| v["name"].as_str()) {
            Some(name) => format!("{product_title} ({name})"),
            None => product_title.clone(),
        },
        "product_type": product_type,
        "is_order_bump": false,
        "unit_price": num_json(pricing.unit_price),
        "quantity": input.quantity as i64,
        "total_price": num_json(pricing.main_subtotal),
        "metadata": { "donation_anonymous": input.donation_anonymous.unwrap_or(false), "buyer_note": input.buyer_note },
    })];
    if let Some(b) = bump.as_ref().filter(|_| input.include_order_bump && pricing.order_bump_amount > 0.0) {
        items.push(json!({
            "order_id": order_id,
            "product_id": b["id"],
            "variant_id": null,
            "product_title": b["title"],
            "product_type": b["type"],
            "is_order_bump": true,
            "unit_price": num_json(pricing.order_bump_amount),
            "quantity": 1,
            "total_price": num_json(pricing.order_bump_amount),
            "metadata": { "donation_anonymous": false, "buyer_note": null },
        }));
    }
    let items_body = Value::Array(items.clone());

    let cancel_order = || async {
        let _ = db.from("orders", Key::Service).eq("id", &order_id).update(json!({ "payment_status": "cancelled" })).await;
    };
    let cancel_booking = || async {
        let _ = db.from("appointment_bookings", Key::Service).eq("order_id", &order_id).update(json!({ "status": "cancelled" })).await;
    };
    let items_failed = || ApiError::internal("Gagal menyimpan item pesanan. Silakan coba lagi.");

    let is_booking = product_type == "appointment" && booking_date.is_some() && booking_start.is_some();
    if is_booking {
        let booking = json!({
            "order_id": order_id,
            "product_id": product_id,
            "buyer_user_id": user.as_ref().map(|u| u.id.clone()),
            "buyer_name": buyer_name,
            "buyer_email": buyer_email,
            "buyer_phone": buyer_phone,
            "booking_date": booking_date,
            "start_time": booking_start,
            "end_time": non_empty(&input.booking_end_time).map(str::to_string).or_else(|| booking_start.clone()),
            "meeting_link": product["metadata"].get("meeting_link").cloned().unwrap_or(Value::Null),
            "notes": input.buyer_note,
            "status": if is_free { "confirmed" } else { "pending_payment" },
        });
        let (items_res, book_res) = tokio::join!(
            db.from("order_items", Key::Service).insert(items_body.clone()),
            db.from("appointment_bookings", Key::Service).insert(booking),
        );
        if book_res.is_err() {
            cancel_order().await;
            return Err(ApiError::conflict("Slot jadwal yang dipilih baru saja dipesan orang lain. Silakan pilih jam lain."));
        }
        if let Err(e) = items_res {
            eprintln!("[checkout] gagal menyimpan order_items: {}", e.message);
            tokio::join!(cancel_order(), cancel_booking());
            return Err(items_failed());
        }
    } else if (is_free || payment_method.is_none())
        && let Err(e) = db.from("order_items", Key::Service).insert(items_body.clone()).await
    {
        eprintln!("[checkout] gagal menyimpan order_items: {}", e.message);
        cancel_order().await;
        return Err(items_failed());
    }

    let order_status_url = format!("{app_url}/orders/{order_number}");

    if let (false, Some(method)) = (is_free, payment_method.as_deref()) {
        let mut charge_items: Vec<ChargeItem> = items
            .iter()
            .map(|i| ChargeItem {
                id: i["product_id"].as_str().unwrap_or_default().to_string(),
                name: i["product_title"].as_str().unwrap_or_default().to_string(),
                price: num(&i["unit_price"]),
                quantity: num(&i["quantity"]),
            })
            .collect();
        if pricing.shipping_cost > 0.0 {
            charge_items.push(ChargeItem {
                id: "SHIPPING".into(),
                name: format!("Ongkos Kirim ({})", courier_name.as_deref().unwrap_or("Kurir")),
                price: pricing.shipping_cost,
                quantity: 1.0,
            });
        }
        if pricing.discount_amount > 0.0 {
            charge_items.push(ChargeItem {
                id: "DISCOUNT".into(),
                name: format!("Diskon Voucher ({})", voucher.as_ref().map(|v| v.code.as_str()).unwrap_or("PROMO")),
                price: -pricing.discount_amount,
                quantity: 1.0,
            });
        }
        let payload = ChargePayload {
            order_id: order_number.clone(),
            gross_amount: pricing.total_amount,
            customer_name: buyer_name.clone(),
            customer_email: input.buyer_email.trim().to_string(),
            customer_phone: buyer_phone.clone(),
            items: charge_items,
            payment_method: method.to_string(),
            callback_url: Some(order_status_url.clone()),
        };
        // order_items insert runs in parallel with the charge for non-appointment orders
        let items_insert = async {
            if is_booking { Ok(Value::Null) } else { db.from("order_items", Key::Service).insert(items_body.clone()).await }
        };
        let (charge, items_res) = tokio::join!(midtrans::create_core_charge(&state.http, &payload), items_insert);

        if let Err(e) = items_res {
            // Don't leave a payable charge behind an order without items
            eprintln!("[checkout] gagal menyimpan order_items: {}", e.message);
            cancel_order().await;
            if matches!(&charge, Ok(c) if !c.is_simulated) {
                let path = format!("/v2/{}/cancel", urlencoding::encode(&order_number));
                midtrans::core_request(&state.http, reqwest::Method::POST, &path, None, false, 10_000).await;
            }
            return Err(items_failed());
        }

        return match charge {
            Ok(c) => {
                let save = db
                    .from("orders", Key::Service)
                    .eq("id", &order_id)
                    .update(json!({
                        "payment_method": method,
                        "payment_instructions": c.instructions,
                        "payment_expires_at": c.instructions.get("expiresAt").cloned().unwrap_or(Value::Null),
                        "midtrans_raw_payload": c.raw,
                    }))
                    .await;
                if let Err(e) = save {
                    // Charge exists at Midtrans; the order page can still recover via the status API
                    eprintln!("[checkout] gagal menyimpan instruksi pembayaran: {}", e.message);
                }
                Ok(with_access_cookie(
                    json!({
                        "orderNumber": order_number,
                        "totalAmount": num_json(pricing.total_amount),
                        "orderStatusUrl": order_status_url,
                        "isSimulated": c.is_simulated,
                    }),
                    &order_number,
                ))
            }
            Err(err) => {
                if is_booking {
                    tokio::join!(cancel_order(), cancel_booking());
                } else {
                    cancel_order().await;
                }
                if err.is_channel_unavailable() {
                    // Hide this channel from checkout until the next detection says otherwise
                    payment_channels::mark_channel_inactive(&state, method, &err.status_message).await;
                    return Err(ApiError::conflict(format!(
                        "{} sedang tidak tersedia. Silakan pilih metode pembayaran lain.",
                        label(method)
                    ))
                    .with_extra(json!({ "unavailableMethod": method })));
                }
                eprintln!("[checkout] charge Midtrans gagal: {err}");
                Err(ApiError::new(StatusCode::BAD_GATEWAY, "Pembayaran belum bisa dibuat. Coba lagi atau pilih metode lain."))
            }
        };
    }

    // Free order (100% voucher, free product): settle through the normal fulfillment path
    sync_order_payment_status(
        &state,
        SyncParams {
            midtrans_order_id: &order_number,
            transaction_status: "settlement",
            fraud_status: None,
            payment_type: Some("free"),
            raw_payload: None,
        },
    )
    .await;

    Ok(with_access_cookie(
        json!({ "orderNumber": order_number, "totalAmount": 0, "orderStatusUrl": order_status_url, "isSimulated": false }),
        &order_number,
    ))
}

fn field_text(v: &Value, k: &str) -> String {
    match v.get(k) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

async fn midtrans_webhook(State(state): State<SharedState>, body: Bytes) -> Response {
    let Ok(payload) = serde_json::from_slice::<Value>(&body) else {
        return ApiError::bad_request("Invalid JSON body").into_response();
    };
    let order_id = field_text(&payload, "order_id");
    let status_code = field_text(&payload, "status_code");
    let gross_amount = field_text(&payload, "gross_amount");
    let signature_key = field_text(&payload, "signature_key");
    let merchant_id = payload.get("merchant_id").and_then(Value::as_str);

    let valid = midtrans::verify_signature(&NotificationSignature {
        order_id: &order_id,
        status_code: &status_code,
        gross_amount: &gross_amount,
        signature_key: &signature_key,
        merchant_id,
    });
    if !valid {
        return ApiError::new(StatusCode::FORBIDDEN, "Invalid Midtrans signature").into_response();
    }
    // Channel-detection probes are cancelled test charges with no order behind them
    if midtrans::is_probe_order_id(&order_id) {
        return private_json(&json!({ "ok": true, "probe": true }));
    }

    let transaction_status = field_text(&payload, "transaction_status");
    let result = sync_order_payment_status(
        &state,
        SyncParams {
            midtrans_order_id: &order_id,
            transaction_status: &transaction_status,
            fraud_status: payload.get("fraud_status").and_then(Value::as_str),
            payment_type: payload.get("payment_type").and_then(Value::as_str),
            raw_payload: Some(Value::Object(payload.as_object().cloned().unwrap_or_else(Map::new))),
        },
    )
    .await;

    if result.simulated {
        return private_json(&json!({ "ok": true, "simulated": true }));
    }
    if !result.found {
        return ApiError::not_found("Order not found").into_response();
    }
    if result.idempotent {
        return private_json(&json!({ "ok": true, "idempotent": true }));
    }
    private_json(&json!({ "ok": true, "status": result.status }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> Value {
        json!({
            "productSlug": "ebook-rust",
            "buyerName": "Budi",
            "buyerEmail": "budi@example.com",
            "buyerPhone": "081234567890",
            "paymentMethod": "qris"
        })
    }

    #[test]
    fn checkout_schema_defaults_and_rules() {
        let ok = parse_checkout(&base()).unwrap();
        assert_eq!(ok.quantity, 1.0);
        assert!(!ok.include_order_bump);
        assert_eq!(ok.payment_method.as_deref(), Some("qris"));

        let mut b = base();
        b["quantity"] = json!(51);
        assert!(parse_checkout(&b).is_err());
        b["quantity"] = json!(1.5);
        assert!(parse_checkout(&b).is_err());

        let mut b = base();
        b["buyerEmail"] = json!("bukan-email");
        assert!(parse_checkout(&b).is_err());
        let mut b = base();
        b["paymentMethod"] = json!("credit_card");
        assert!(parse_checkout(&b).is_err());
        let mut b = base();
        b["paymentMethod"] = Value::Null;
        assert!(parse_checkout(&b).unwrap().payment_method.is_none());
        let mut b = base();
        b["buyerPhone"] = json!("0812");
        assert!(parse_checkout(&b).is_err());
        let mut b = base();
        b["voucherCode"] = json!("X".repeat(41));
        assert!(parse_checkout(&b).is_err());
        let mut b = base();
        b["shippingAddress"] = json!({ "recipient": "Budi", "province": "DKI", "city": "Jakarta", "address": "Jl. Mawar 1", "postalCode": "12345", "extra": 1 });
        assert_eq!(parse_checkout(&b).unwrap().shipping_address.unwrap().postal_code, "12345");
        b["shippingAddress"]["address"] = json!("Jl");
        assert!(parse_checkout(&b).is_err());
        assert!(parse_checkout(&json!([])).is_err());
    }

    #[test]
    fn email_rule() {
        assert!(is_email("a.b+c@sub.example.co.id"));
        assert!(!is_email(".a@example.com"));
        assert!(!is_email("a..b@example.com"));
        assert!(!is_email("a@example"));
        assert!(!is_email("a@example.c"));
    }
}
