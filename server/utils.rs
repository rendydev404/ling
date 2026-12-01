//! Small helpers (port of `src/lib/utils.ts`) plus JSON/time utilities shared by the
//! storefront, checkout and order modules.

use std::future::Future;

use chrono::{SecondsFormat, Utc};
use rand::Rng;
use serde_json::Value;

pub fn slugify(text: &str) -> String {
    let lowered = text.to_lowercase();
    let kept: String = lowered
        .trim()
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c.is_whitespace() || *c == '-')
        .collect();
    let mut out = String::with_capacity(kept.len());
    let mut last_dash = false;
    for c in kept.chars() {
        let c = if c.is_whitespace() { '-' } else { c };
        if c == '-' {
            if last_dash {
                continue;
            }
            last_dash = true;
        } else {
            last_dash = false;
        }
        out.push(c);
    }
    out.trim_matches('-').to_string()
}

pub fn normalize_phone_id(phone: &str) -> String {
    let digits: String = phone.chars().filter(char::is_ascii_digit).collect();
    if let Some(rest) = digits.strip_prefix('0') {
        return format!("62{rest}");
    }
    digits
}

const BASE36: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";

/// `LNG-YYMMDD-XXXXX` (date in the server clock, UTC on Vercel — same as the Next app).
pub fn generate_order_number() -> String {
    let now = Utc::now();
    let mut rng = rand::thread_rng();
    let rand: String = (0..5).map(|_| BASE36[rng.gen_range(0..36)] as char).collect::<String>().to_uppercase();
    format!("LNG-{}-{}", now.format("%y%m%d"), rand)
}

pub fn generate_ticket_code() -> String {
    const CHARS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut rng = rand::thread_rng();
    let code: String = (0..6).map(|_| CHARS[rng.gen_range(0..CHARS.len())] as char).collect();
    format!("EVT-{code}")
}

/// Referral code from a name/email: up to 6 alphanumerics (padded with X to 4) + 3 digits.
pub fn generate_referral_code_from(name: &str) -> String {
    let mut base: String = name.to_uppercase().chars().filter(|c| c.is_ascii_uppercase() || c.is_ascii_digit()).take(6).collect();
    while base.len() < 4 {
        base.push('X');
    }
    let num = rand::thread_rng().gen_range(100..1000);
    format!("{base}{num}")
}

/// Referral code without a name (`PARTNER` base, like the Next app's fallback).
pub fn generate_referral_code() -> String {
    generate_referral_code_from("PARTNER")
}

/// `Intl.NumberFormat("id-ID", { style: "currency", currency: "IDR" })` → `Rp 1.250.000`
/// (non-breaking space, no decimals).
pub fn format_idr(amount: f64) -> String {
    let rounded = amount.round() as i64;
    let digits = rounded.unsigned_abs().to_string();
    let mut grouped = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push('.');
        }
        grouped.push(c);
    }
    if rounded < 0 { format!("-Rp\u{a0}{grouped}") } else { format!("Rp\u{a0}{grouped}") }
}

/// Current time as JS `Date#toISOString()` (`2026-01-01T00:00:00.000Z`).
pub fn now_iso() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
}

/// Reads a JSON number or numeric string (PostgREST may return `numeric` either way).
pub fn num(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap_or(0.0),
        Value::String(s) => s.trim().parse().unwrap_or(0.0),
        _ => 0.0,
    }
}

/// Like `num` but keeps "missing/null" distinct.
pub fn opt_num(v: &Value) -> Option<f64> {
    match v {
        Value::Null => None,
        Value::Number(_) | Value::String(_) => Some(num(v)),
        _ => None,
    }
}

/// Money/number as JSON: whole values serialize as integers (`300000`, not `300000.0`),
/// matching what the Next app's JSON looked like.
pub fn num_json(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 9.0e15 { Value::from(n as i64) } else { Value::from(n) }
}

/// Non-empty string field.
pub fn str_field<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str).filter(|s| !s.trim().is_empty())
}

/// Runs work after the response when possible. Uses Vercel's `waitUntil` when the runtime's
/// per-request state was injected into the request extensions; otherwise a detached Tokio task
/// (fine locally and on warm instances; never use this for payment-critical work).
pub fn run_after<F>(wait: Option<&vercel_runtime::AppState>, fut: F)
where
    F: Future<Output = ()> + Send + 'static,
{
    match wait {
        Some(state) => state.wait_until(fut),
        None => {
            tokio::spawn(fut);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugify_matches_ts() {
        assert_eq!(slugify("  Kelas Online: Belajar Rust!  "), "kelas-online-belajar-rust");
        assert_eq!(slugify("a -- b"), "a-b");
        assert_eq!(slugify("-x-"), "x");
    }

    #[test]
    fn phone_normalization() {
        assert_eq!(normalize_phone_id("0812-3456-789"), "628123456789");
        assert_eq!(normalize_phone_id("+62 812 3456"), "628123456");
        assert_eq!(normalize_phone_id("812"), "812");
    }

    #[test]
    fn generated_codes_have_expected_shape() {
        let n = generate_order_number();
        assert!(n.starts_with("LNG-") && n.len() == 16, "{n}");
        assert!(generate_ticket_code().starts_with("EVT-"));
        let r = generate_referral_code_from("ab@x.com");
        assert!(r.starts_with("ABXCOM") && r.len() == 9, "{r}");
        assert!(generate_referral_code_from("a").starts_with("AXXX"));
    }

    #[test]
    fn idr_format() {
        assert_eq!(format_idr(1250000.0), "Rp\u{a0}1.250.000");
        assert_eq!(format_idr(500.0), "Rp\u{a0}500");
        assert_eq!(format_idr(0.0), "Rp\u{a0}0");
    }

    #[test]
    fn number_helpers() {
        assert_eq!(num(&Value::from("150000.00")), 150000.0);
        assert_eq!(num_json(300000.0), Value::from(300000));
        assert_eq!(num_json(1.5), Value::from(1.5));
    }
}
