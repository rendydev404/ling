//! Midtrans Core API (port of `src/lib/midtrans.ts`): config, charges, status lookups,
//! notification signature verification and status mapping.

use std::sync::OnceLock;
use std::time::Duration;

use base64::Engine;
use chrono::{DateTime, NaiveDateTime, SecondsFormat, Utc};
use regex::Regex;
use reqwest::{Client, Method};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha512};
use subtle::ConstantTimeEq;

use crate::payment_methods::{PAYMENT_METHOD_CODES, group, is_payment_method_code};

/// Same rule as the TS helper: unset, blank or a `xxxxxxxx` template value.
fn is_placeholder(v: Option<&str>) -> bool {
    match v {
        None => true,
        Some(s) => {
            let t = s.trim();
            t.is_empty() || t.contains("xxxxxxxx")
        }
    }
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

fn server_key() -> Option<String> {
    let k = env("MIDTRANS_SERVER_KEY")?;
    (!is_placeholder(Some(&k))).then(|| k.trim().to_string())
}

pub fn is_configured() -> bool {
    server_key().is_some()
}

pub fn is_production() -> bool {
    env("MIDTRANS_IS_PRODUCTION").as_deref() == Some("true")
}

pub fn merchant_id() -> Option<String> {
    let m = env("MIDTRANS_MERCHANT_ID")?;
    let m = m.trim().to_string();
    (!is_placeholder(Some(&m))).then_some(m)
}

pub fn core_api_base_url() -> &'static str {
    base_url_for(is_production())
}

fn base_url_for(production: bool) -> &'static str {
    if production { "https://api.midtrans.com" } else { "https://api.sandbox.midtrans.com" }
}

fn mask_secret(v: Option<&str>) -> Value {
    if is_placeholder(v) {
        return Value::Null;
    }
    let s: Vec<char> = v.unwrap_or("").trim().chars().collect();
    if s.len() <= 14 {
        let head: String = s.iter().take(4).collect();
        return Value::from(format!("{head}••••"));
    }
    let head: String = s.iter().take(11).collect();
    let tail: String = s[s.len() - 4..].iter().collect();
    Value::from(format!("{head}••••••••{tail}"))
}

/// Same fields as `getMidtransConfigSummary` (`MidtransConfigSummary`).
pub fn config_summary(app_url: &str) -> Value {
    json!({
        "isConfigured": is_configured(),
        "isProduction": is_production(),
        "merchantId": merchant_id(),
        "clientKeyMasked": mask_secret(env("NEXT_PUBLIC_MIDTRANS_CLIENT_KEY").as_deref()),
        "serverKeyMasked": mask_secret(env("MIDTRANS_SERVER_KEY").as_deref()),
        "signatureKeyMasked": mask_secret(env("MIDTRANS_SIGNATURE_KEY").as_deref()),
        "webhookUrl": format!("{}/api/webhooks/midtrans", app_url.trim_end_matches('/')),
    })
}

/// Methods enabled for this merchant (`MIDTRANS_ENABLED_METHODS`, comma separated); all when unset.
pub fn enabled_payment_methods() -> Vec<String> {
    parse_enabled_methods(env("MIDTRANS_ENABLED_METHODS").as_deref())
}

pub fn parse_enabled_methods(raw: Option<&str>) -> Vec<String> {
    let all = || PAYMENT_METHOD_CODES.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let Some(raw) = raw.map(str::trim).filter(|s| !s.is_empty()) else { return all() };
    let picked: Vec<String> =
        raw.split(',').map(|s| s.trim().to_lowercase()).filter(|s| is_payment_method_code(s)).collect();
    if picked.is_empty() { all() } else { picked }
}

/// `${NEXT_PUBLIC_APP_URL}/api/webhooks/midtrans` when the app URL is public HTTPS.
fn public_notification_url() -> Option<String> {
    let app = env("NEXT_PUBLIC_APP_URL").unwrap_or_default();
    let app = app.trim().trim_end_matches('/');
    if !app.starts_with("https://") {
        return None;
    }
    let parsed = url::Url::parse(app).ok()?;
    let host = parsed.host_str()?;
    if host == "localhost" || host == "127.0.0.1" || host.ends_with(".local") {
        return None;
    }
    Some(format!("{app}/api/webhooks/midtrans"))
}

/// The method-specific part of a Core API `/v2/charge` body.
pub fn build_charge_method_params(method: &str, callback_url: Option<&str>) -> Value {
    match method {
        "qris" => json!({ "payment_type": "qris", "qris": { "acquirer": "gopay" } }),
        "gopay" => json!({
            "payment_type": "gopay",
            "gopay": match callback_url {
                Some(u) => json!({ "enable_callback": true, "callback_url": u }),
                None => json!({}),
            },
        }),
        "shopeepay" => json!({
            "payment_type": "shopeepay",
            "shopeepay": match callback_url {
                Some(u) => json!({ "callback_url": u }),
                None => json!({}),
            },
        }),
        "mandiri_bill" => json!({
            "payment_type": "echannel",
            "echannel": { "bill_info1": "Pembayaran", "bill_info2": "Pesanan Ling" },
        }),
        "permata_va" => json!({ "payment_type": "bank_transfer", "bank_transfer": { "bank": "permata" } }),
        other => json!({
            "payment_type": "bank_transfer",
            "bank_transfer": { "bank": other.replace("_va", "") },
        }),
    }
}

/// Midtrans returns times as `YYYY-MM-DD HH:mm:ss` in WIB (UTC+7); converts to ISO UTC.
pub fn parse_midtrans_time(value: &Value) -> Option<String> {
    let s = value.as_str()?.trim();
    if s.is_empty() {
        return None;
    }
    let iso = format!("{}+07:00", s.replacen(' ', "T", 1));
    let dt = DateTime::parse_from_rfc3339(&iso)
        .ok()
        .or_else(|| {
            NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S")
                .ok()
                .and_then(|n| n.and_local_timezone(chrono::FixedOffset::east_opt(7 * 3600)?).single())
        })?;
    Some(dt.with_timezone(&Utc).to_rfc3339_opts(SecondsFormat::Millis, true))
}

fn str_of(data: &Value, key: &str) -> Option<String> {
    data.get(key).and_then(Value::as_str).map(str::to_string)
}

fn set_opt(obj: &mut Map<String, Value>, key: &str, v: Option<String>) {
    if let Some(v) = v {
        obj.insert(key.to_string(), Value::from(v));
    }
}

/// Normalizes a charge response into the `PaymentInstructions` our payment UI renders.
/// Fields that are `undefined` in TS are omitted (not null).
pub fn extract_payment_instructions(method: &str, data: &Value) -> Value {
    let empty = vec![];
    let actions = data.get("actions").and_then(Value::as_array).unwrap_or(&empty);
    let action_url = |name: &str| {
        actions
            .iter()
            .find(|a| a.get("name").and_then(Value::as_str) == Some(name))
            .and_then(|a| str_of(a, "url"))
    };
    let mut o = Map::new();
    o.insert("method".into(), Value::from(method));
    o.insert("group".into(), Value::from(group(method)));
    o.insert("transactionId".into(), str_of(data, "transaction_id").map(Value::from).unwrap_or(Value::Null));
    o.insert(
        "expiresAt".into(),
        data.get("expiry_time").and_then(parse_midtrans_time).map(Value::from).unwrap_or(Value::Null),
    );
    match method {
        "qris" => {
            set_opt(&mut o, "qrString", str_of(data, "qr_string"));
            set_opt(&mut o, "qrImageUrl", action_url("generate-qr-code"));
        }
        "gopay" | "shopeepay" => {
            set_opt(&mut o, "qrImageUrl", action_url("generate-qr-code"));
            set_opt(&mut o, "deeplinkUrl", action_url("deeplink-redirect"));
        }
        "mandiri_bill" => {
            o.insert("bank".into(), Value::from("mandiri"));
            set_opt(&mut o, "billerCode", str_of(data, "biller_code"));
            set_opt(&mut o, "billKey", str_of(data, "bill_key"));
        }
        "permata_va" => {
            o.insert("bank".into(), Value::from("permata"));
            set_opt(&mut o, "vaNumber", str_of(data, "permata_va_number"));
        }
        _ => {
            let bank = method.replace("_va", "");
            let vas = data.get("va_numbers").and_then(Value::as_array).cloned().unwrap_or_default();
            let va = vas
                .iter()
                .find(|v| v.get("bank").and_then(Value::as_str) == Some(bank.as_str()))
                .or_else(|| vas.first())
                .and_then(|v| str_of(v, "va_number"));
            o.insert("bank".into(), Value::from(bank));
            set_opt(&mut o, "vaNumber", va);
        }
    }
    Value::Object(o)
}

fn build_simulated_instructions(method: &str, order_id: &str) -> Value {
    let mut digits: String = order_id.chars().filter(char::is_ascii_digit).collect();
    while digits.len() < 10 {
        digits.push('7');
    }
    digits.truncate(10);
    let minutes = if group(method) == "va" { 24 * 60 } else { 15 };
    let expires = (Utc::now() + chrono::Duration::minutes(minutes)).to_rfc3339_opts(SecondsFormat::Millis, true);
    let mut o = Map::new();
    o.insert("method".into(), Value::from(method));
    o.insert("group".into(), Value::from(group(method)));
    o.insert("transactionId".into(), Value::from(format!("sim-{order_id}")));
    o.insert("expiresAt".into(), Value::from(expires));
    o.insert("isSimulated".into(), Value::Bool(true));
    match method {
        "qris" => {
            o.insert("qrString".into(), Value::from(format!("SIMULASI-LING-QRIS-{order_id}")));
        }
        "gopay" | "shopeepay" => {}
        "mandiri_bill" => {
            o.insert("bank".into(), Value::from("mandiri"));
            o.insert("billerCode".into(), Value::from("70012"));
            o.insert("billKey".into(), Value::from(format!("9{digits}1")));
        }
        other => {
            o.insert("bank".into(), Value::from(other.replace("_va", "")));
            o.insert("vaNumber".into(), Value::from(format!("8808{digits}")));
        }
    }
    Value::Object(o)
}

pub struct ChargeItem {
    pub id: String,
    pub name: String,
    pub price: f64,
    pub quantity: f64,
}

pub struct ChargePayload {
    pub order_id: String,
    pub gross_amount: f64,
    pub customer_name: String,
    pub customer_email: String,
    pub customer_phone: String,
    pub items: Vec<ChargeItem>,
    pub payment_method: String,
    pub callback_url: Option<String>,
}

pub struct ChargeResult {
    pub instructions: Value,
    pub is_simulated: bool,
    pub raw: Value,
}

#[derive(Debug, Clone)]
pub struct ChargeError {
    pub status_code: String,
    pub status_message: String,
}

impl ChargeError {
    /// Midtrans says this payment channel is not activated for the merchant.
    pub fn is_channel_unavailable(&self) -> bool {
        is_channel_unavailable_error(&self.status_code, &self.status_message)
    }
}

impl std::fmt::Display for ChargeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Midtrans Core API error ({}): {}", self.status_code, self.status_message)
    }
}

pub fn is_channel_unavailable_error(status_code: &str, message: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"(?i)not (been )?activ|not (yet )?(available|enabled|allowed|supported)|inactive|deactivated|disabled")
            .expect("regex")
    });
    status_code == "402" || re.is_match(message)
}

fn truncate_chars(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// Builds the full `/v2/charge` body (items normalized like the TS: ids/names ≤ 50 chars,
/// integer prices, gross = sum of items when there are items).
pub fn build_charge_body(p: &ChargePayload) -> Value {
    let items: Vec<Value> = p
        .items
        .iter()
        .map(|i| {
            json!({
                "id": truncate_chars(&i.id, 50),
                "price": i.price.round() as i64,
                "quantity": (i.quantity.round() as i64).max(1),
                "name": truncate_chars(&i.name, 50),
            })
        })
        .collect();
    let items_total: i64 = items
        .iter()
        .map(|i| i["price"].as_i64().unwrap_or(0) * i["quantity"].as_i64().unwrap_or(1))
        .sum();
    let gross = if items.is_empty() { p.gross_amount.round() as i64 } else { items_total };
    let mut body = json!({
        "transaction_details": { "order_id": p.order_id, "gross_amount": gross },
        "customer_details": {
            "first_name": truncate_chars(&p.customer_name, 50),
            "email": p.customer_email,
            "phone": p.customer_phone,
        },
    });
    if !items.is_empty() {
        body["item_details"] = Value::Array(items);
    }
    if let (Some(obj), Value::Object(extra)) =
        (body.as_object_mut(), build_charge_method_params(&p.payment_method, p.callback_url.as_deref()))
    {
        obj.extend(extra);
    }
    body
}

pub async fn create_core_charge(http: &Client, payload: &ChargePayload) -> Result<ChargeResult, ChargeError> {
    if !is_configured() {
        return Ok(ChargeResult {
            instructions: build_simulated_instructions(&payload.payment_method, &payload.order_id),
            is_simulated: true,
            raw: Value::Null,
        });
    }
    let body = build_charge_body(payload);
    let res = core_request(http, Method::POST, "/v2/charge", Some(&body), true, 15_000).await;
    if !res.ok {
        return Err(ChargeError { status_code: res.status_code, status_message: res.status_message });
    }
    Ok(ChargeResult {
        instructions: extract_payment_instructions(&payload.payment_method, &res.data),
        is_simulated: false,
        raw: res.data,
    })
}

pub struct CoreResponse {
    pub ok: bool,
    pub status_code: String,
    pub status_message: String,
    pub data: Value,
}

fn basic_auth() -> String {
    let key = env("MIDTRANS_SERVER_KEY").unwrap_or_default();
    format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("{}:", key.trim())))
}

/// Low-level Core API call. `status_code` in the body is the real result (Midtrans may answer
/// HTTP 200 on errors).
pub async fn core_request(
    http: &Client,
    method: Method,
    path: &str,
    body: Option<&Value>,
    append_notification: bool,
    timeout_ms: u64,
) -> CoreResponse {
    let mut req = http
        .request(method, format!("{}{}", core_api_base_url(), path))
        .header("Content-Type", "application/json")
        .header("Accept", "application/json")
        .header("Authorization", basic_auth())
        .timeout(Duration::from_millis(timeout_ms));
    if let Some(url) = append_notification.then(public_notification_url).flatten() {
        req = req.header("X-Append-Notification", url);
    }
    if let Some(b) = body {
        req = req.json(b);
    }
    match req.send().await {
        Ok(res) => {
            let http_ok = res.status().is_success();
            let http_status = res.status().as_u16();
            let text = res.text().await.unwrap_or_default();
            let data: Value = serde_json::from_str(&text).ok().filter(Value::is_object).unwrap_or_else(|| json!({}));
            let status_code = match data.get("status_code") {
                Some(Value::String(s)) => s.clone(),
                Some(Value::Null) | None => http_status.to_string(),
                Some(other) => other.to_string(),
            };
            let status_message = data
                .get("status_message")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| truncate_chars(&text, 300));
            CoreResponse { ok: http_ok && (status_code == "200" || status_code == "201"), status_code, status_message, data }
        }
        Err(e) => CoreResponse { ok: false, status_code: "network".into(), status_message: e.to_string(), data: json!({}) },
    }
}

/// `active: None` means "could not tell".
pub struct ProbeResult {
    pub active: Option<bool>,
    pub reason: Option<String>,
}

/// Midtrans has no "list active channels" API: charge Rp10.000 with a `PROBE-` order id and
/// cancel it immediately.
pub async fn probe_channel(http: &Client, method: &str) -> ProbeResult {
    let order_id = truncate_chars(&format!("PROBE-{}-{method}", to_base36(Utc::now().timestamp_millis() as u64)), 50);
    let mut body = json!({
        "transaction_details": { "order_id": order_id, "gross_amount": 10000 },
        "item_details": [{ "id": "PROBE", "price": 10000, "quantity": 1, "name": "Cek channel (dibatalkan)" }],
        "customer_details": { "first_name": "Probe", "email": "probe@example.com" },
    });
    if let (Some(obj), Value::Object(extra)) = (body.as_object_mut(), build_charge_method_params(method, None)) {
        obj.extend(extra);
    }
    let res = core_request(http, Method::POST, "/v2/charge", Some(&body), false, 15_000).await;
    if res.ok {
        let path = format!("/v2/{}/cancel", urlencoding::encode(&order_id));
        core_request(http, Method::POST, &path, None, false, 15_000).await;
        return ProbeResult { active: Some(true), reason: None };
    }
    if is_channel_unavailable_error(&res.status_code, &res.status_message) {
        return ProbeResult { active: Some(false), reason: Some(truncate_chars(&res.status_message, 160)) };
    }
    ProbeResult { active: None, reason: Some(format!("{}: {}", res.status_code, truncate_chars(&res.status_message, 140))) }
}

fn to_base36(mut n: u64) -> String {
    const D: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if n == 0 {
        return "0".into();
    }
    let mut out = vec![];
    while n > 0 {
        out.push(D[(n % 36) as usize]);
        n /= 36;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

pub fn is_probe_order_id(order_id: &str) -> bool {
    order_id.starts_with("PROBE-")
}

pub struct StatusResult {
    pub order_id: String,
    pub status_code: String,
    pub transaction_status: String,
    pub fraud_status: Option<String>,
    pub payment_type: Option<String>,
    pub gross_amount: Option<String>,
    pub merchant_id: Option<String>,
    pub raw: Value,
}

/// `GET /v2/{order_id}/status`; None when unconfigured, missing, or for another merchant.
pub async fn get_transaction_status(http: &Client, order_id: &str) -> Option<StatusResult> {
    if !is_configured() || order_id.is_empty() {
        return None;
    }
    let res = http
        .get(format!("{}/v2/{}/status", core_api_base_url(), urlencoding::encode(order_id)))
        .header("Accept", "application/json")
        .header("Authorization", basic_auth())
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .ok()?;
    if !res.status().is_success() {
        return None;
    }
    let data: Value = res.json().await.ok()?;
    parse_status_response(&data, order_id, merchant_id().as_deref())
}

fn parse_status_response(data: &Value, order_id: &str, configured_merchant: Option<&str>) -> Option<StatusResult> {
    let status_code = match data.get("status_code") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    };
    let tx = data.get("transaction_status").filter(|v| !v.is_null() && v.as_str() != Some(""))?;
    if status_code == "404" {
        return None;
    }
    let remote_merchant = str_of(data, "merchant_id");
    if let (Some(cfg), Some(remote)) = (configured_merchant, remote_merchant.as_deref())
        && !remote.is_empty()
        && remote != cfg
    {
        return None;
    }
    let as_text = |v: &Value| v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string());
    Some(StatusResult {
        order_id: data.get("order_id").filter(|v| !v.is_null()).map(as_text).unwrap_or_else(|| order_id.to_string()),
        status_code,
        transaction_status: as_text(tx),
        fraud_status: str_of(data, "fraud_status"),
        payment_type: str_of(data, "payment_type"),
        gross_amount: str_of(data, "gross_amount"),
        merchant_id: remote_merchant,
        raw: data.clone(),
    })
}

fn matches_sha512(order_id: &str, status_code: &str, gross_amount: &str, signature: &str, secret: &str) -> bool {
    let expected = hex::encode(Sha512::digest(format!("{order_id}{status_code}{gross_amount}{secret}").as_bytes()));
    let actual = signature.trim().to_lowercase();
    let (e, a) = (expected.as_bytes(), actual.as_bytes());
    e.len() == a.len() && bool::from(e.ct_eq(a))
}

pub struct NotificationSignature<'a> {
    pub order_id: &'a str,
    pub status_code: &'a str,
    pub gross_amount: &'a str,
    pub signature_key: &'a str,
    pub merchant_id: Option<&'a str>,
}

/// Pure verification: merchant check, then any candidate secret matching.
pub fn verify_signature_with(p: &NotificationSignature, configured_merchant: Option<&str>, candidate_keys: &[String]) -> bool {
    if let (Some(cfg), Some(given)) = (configured_merchant, p.merchant_id)
        && !given.is_empty()
        && given.trim() != cfg
    {
        return false;
    }
    candidate_keys
        .iter()
        .any(|k| matches_sha512(p.order_id, p.status_code, p.gross_amount, p.signature_key, k))
}

/// Candidate secrets: every key in `MIDTRANS_SIGNATURE_KEY` (comma separated, Access Keys v2),
/// then the legacy `MIDTRANS_SERVER_KEY`.
fn candidate_keys(signature_env: Option<&str>, server_env: Option<&str>) -> Vec<String> {
    signature_env
        .unwrap_or("")
        .split(',')
        .chain(std::iter::once(server_env.unwrap_or("")))
        .map(str::trim)
        .filter(|k| !is_placeholder(Some(k)))
        .map(str::to_string)
        .collect()
}

pub fn verify_signature(p: &NotificationSignature) -> bool {
    let keys = candidate_keys(env("MIDTRANS_SIGNATURE_KEY").as_deref(), env("MIDTRANS_SERVER_KEY").as_deref());
    if keys.is_empty() {
        return false;
    }
    verify_signature_with(p, merchant_id().as_deref(), &keys)
}

pub fn map_status(transaction_status: &str, fraud_status: Option<&str>) -> &'static str {
    match transaction_status {
        "capture" => {
            if fraud_status == Some("challenge") {
                "pending"
            } else {
                "paid"
            }
        }
        "settlement" => "paid",
        "pending" => "pending",
        "expire" => "expired",
        "cancel" | "deny" => "cancelled",
        "refund" | "partial_refund" => "refunded",
        _ => "pending",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sig(order: &str, code: &str, gross: &str, key: &str) -> String {
        hex::encode(Sha512::digest(format!("{order}{code}{gross}{key}").as_bytes()))
    }

    #[test]
    fn verifies_signature_and_rejects_tampering() {
        let key = "Mid-server-test-key-12345".to_string();
        let s = sig("LNG-261123-ABC12", "200", "299000.00", &key);
        let ok = NotificationSignature {
            order_id: "LNG-261123-ABC12",
            status_code: "200",
            gross_amount: "299000.00",
            signature_key: &s,
            merchant_id: None,
        };
        assert!(verify_signature_with(&ok, None, std::slice::from_ref(&key)));
        let upper = s.to_uppercase();
        assert!(verify_signature_with(&NotificationSignature { signature_key: &upper, ..ok }, None, std::slice::from_ref(&key)));
        let tampered = NotificationSignature { gross_amount: "10000.00", ..ok };
        assert!(!verify_signature_with(&tampered, None, std::slice::from_ref(&key)));
        assert!(!verify_signature_with(&ok, None, &[]));
    }

    #[test]
    fn prefers_signature_key_list_and_enforces_merchant() {
        let keys = candidate_keys(Some(" Mid-server-sig-old , Mid-server-sig-secret-99999"), Some("Mid-server-test-key-12345"));
        assert_eq!(keys, vec!["Mid-server-sig-old", "Mid-server-sig-secret-99999", "Mid-server-test-key-12345"]);
        let s = sig("LNG-261123-PROD1", "200", "150000.00", "Mid-server-sig-secret-99999");
        let p = NotificationSignature {
            order_id: "LNG-261123-PROD1",
            status_code: "200",
            gross_amount: "150000.00",
            signature_key: &s,
            merchant_id: Some("M868096796"),
        };
        assert!(verify_signature_with(&p, Some("M868096796"), &keys));
        let wrong = NotificationSignature { merchant_id: Some("M000000000"), ..p };
        assert!(!verify_signature_with(&wrong, Some("M868096796"), &keys));
        // Placeholders never count as keys
        assert!(candidate_keys(Some(""), Some("SB-Mid-server-xxxxxxxxxxxx")).is_empty());
    }

    #[test]
    fn base_urls() {
        assert_eq!(base_url_for(true), "https://api.midtrans.com");
        assert_eq!(base_url_for(false), "https://api.sandbox.midtrans.com");
    }

    #[test]
    fn builds_charge_params_per_method() {
        assert_eq!(build_charge_method_params("qris", None), json!({ "payment_type": "qris", "qris": { "acquirer": "gopay" } }));
        assert_eq!(
            build_charge_method_params("bca_va", None),
            json!({ "payment_type": "bank_transfer", "bank_transfer": { "bank": "bca" } })
        );
        assert_eq!(
            build_charge_method_params("permata_va", None),
            json!({ "payment_type": "bank_transfer", "bank_transfer": { "bank": "permata" } })
        );
        assert_eq!(build_charge_method_params("mandiri_bill", None)["payment_type"], "echannel");
        assert_eq!(
            build_charge_method_params("gopay", Some("https://x.test/orders/1")),
            json!({ "payment_type": "gopay", "gopay": { "enable_callback": true, "callback_url": "https://x.test/orders/1" } })
        );
        assert_eq!(build_charge_method_params("shopeepay", None), json!({ "payment_type": "shopeepay", "shopeepay": {} }));
    }

    #[test]
    fn charge_body_normalizes_items() {
        let body = build_charge_body(&ChargePayload {
            order_id: "LNG-1".into(),
            gross_amount: 999.0,
            customer_name: "A".repeat(60),
            customer_email: "a@b.c".into(),
            customer_phone: "62812".into(),
            items: vec![
                ChargeItem { id: "p1".into(), name: "Produk".into(), price: 100000.4, quantity: 2.0 },
                ChargeItem { id: "DISCOUNT".into(), name: "Diskon".into(), price: -20000.0, quantity: 1.0 },
            ],
            payment_method: "bni_va".into(),
            callback_url: None,
        });
        assert_eq!(body["transaction_details"]["gross_amount"], 180000);
        assert_eq!(body["customer_details"]["first_name"].as_str().unwrap().len(), 50);
        assert_eq!(body["bank_transfer"]["bank"], "bni");
        assert_eq!(body["item_details"][0]["price"], 100000);
    }

    #[test]
    fn extracts_payment_instructions() {
        let va = extract_payment_instructions(
            "bni_va",
            &json!({ "transaction_id": "trx-1", "expiry_time": "2026-11-25 10:00:00", "va_numbers": [{ "bank": "bni", "va_number": "9881234567890" }] }),
        );
        assert_eq!(va["vaNumber"], "9881234567890");
        assert_eq!(va["bank"], "bni");
        assert_eq!(va["group"], "va");
        assert_eq!(va["expiresAt"], "2026-11-25T03:00:00.000Z");

        let permata = extract_payment_instructions("permata_va", &json!({ "permata_va_number": "8562000" }));
        assert_eq!(permata["vaNumber"], "8562000");
        assert_eq!(permata["transactionId"], Value::Null);

        let mandiri = extract_payment_instructions("mandiri_bill", &json!({ "biller_code": "70012", "bill_key": "990000000260" }));
        assert_eq!(mandiri["billerCode"], "70012");
        assert_eq!(mandiri["billKey"], "990000000260");

        let qris = extract_payment_instructions(
            "qris",
            &json!({ "qr_string": "00020101021226...", "actions": [{ "name": "generate-qr-code", "url": "https://api.midtrans.com/v2/qris/x/qr-code" }] }),
        );
        assert_eq!(qris["qrString"], "00020101021226...");
        assert!(qris["qrImageUrl"].as_str().unwrap().contains("qr-code"));

        let gopay = extract_payment_instructions("gopay", &json!({ "actions": [{ "name": "deeplink-redirect", "url": "gojek://gopay/merchanttransfer?x=1" }] }));
        assert!(gopay["deeplinkUrl"].as_str().unwrap().starts_with("gojek://"));
        assert!(gopay.get("qrImageUrl").is_none(), "undefined fields are omitted");

        assert_eq!(parse_midtrans_time(&json!("bukan tanggal")), None);
        assert_eq!(parse_midtrans_time(&json!(null)), None);
    }

    #[test]
    fn simulated_instructions() {
        let sim = build_simulated_instructions("bca_va", "LNG-261124-K7Q2M");
        assert_eq!(sim["vaNumber"], "88082611247277");
        assert_eq!(sim["isSimulated"], true);
        let m = build_simulated_instructions("mandiri_bill", "LNG-1");
        assert_eq!(m["billKey"], "917777777771");
    }

    #[test]
    fn enabled_methods_filter() {
        assert_eq!(parse_enabled_methods(Some("qris, bca_va, unknown")), vec!["qris", "bca_va"]);
        assert!(parse_enabled_methods(None).contains(&"mandiri_bill".to_string()));
        assert_eq!(parse_enabled_methods(Some("nope")).len(), PAYMENT_METHOD_CODES.len());
    }

    #[test]
    fn maps_statuses() {
        assert_eq!(map_status("settlement", None), "paid");
        assert_eq!(map_status("capture", Some("accept")), "paid");
        assert_eq!(map_status("capture", Some("challenge")), "pending");
        assert_eq!(map_status("pending", None), "pending");
        assert_eq!(map_status("expire", None), "expired");
        assert_eq!(map_status("cancel", None), "cancelled");
        assert_eq!(map_status("deny", None), "cancelled");
        assert_eq!(map_status("refund", None), "refunded");
        assert_eq!(map_status("weird", None), "pending");
    }

    #[test]
    fn channel_unavailable_classification() {
        assert!(is_channel_unavailable_error("402", "Payment channel is not activated."));
        assert!(is_channel_unavailable_error("400", "Payment type is not available"));
        assert!(!is_channel_unavailable_error("401", "Access denied due to unauthorized transaction"));
        assert!(!is_channel_unavailable_error("500", "Internal server error"));
    }

    #[test]
    fn status_response_parsing() {
        let data = json!({ "status_code": "200", "transaction_status": "settlement", "order_id": "LNG-1", "merchant_id": "M1", "payment_type": "qris" });
        let r = parse_status_response(&data, "LNG-1", Some("M1")).unwrap();
        assert_eq!(r.transaction_status, "settlement");
        assert!(parse_status_response(&data, "LNG-1", Some("M2")).is_none());
        assert!(parse_status_response(&json!({ "status_code": "404", "transaction_status": "x" }), "a", None).is_none());
        assert!(parse_status_response(&json!({ "status_code": "200" }), "a", None).is_none());
    }

    #[test]
    fn masks_secrets() {
        assert_eq!(mask_secret(Some("SB-Mid-server-abcdefghijkl")), Value::from("SB-Mid-serv••••••••ijkl"));
        assert_eq!(mask_secret(Some("short")), Value::from("shor••••"));
        assert_eq!(mask_secret(None), Value::Null);
    }
}
