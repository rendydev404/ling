//! Pricing, vouchers, affiliate commission and appointment slots
//! (port of `src/lib/checkout-engine.ts`). Pure functions over PostgREST rows.

use std::collections::HashSet;

use chrono::{DateTime, Utc};
use serde_json::Value;

use crate::utils::{format_idr, num, opt_num};

/// Voucher columns selected wherever a voucher is validated.
pub const VOUCHER_COLUMNS: &str = "id, code, discount_type, discount_value, max_discount_amount, min_order_amount, max_uses, used_count, applicable_product_id, starts_at, expires_at, is_active, created_at";

#[derive(Debug, Clone, Default)]
pub struct Voucher {
    pub id: String,
    pub code: String,
    pub discount_type: String,
    pub discount_value: f64,
    pub max_discount_amount: Option<f64>,
    pub min_order_amount: f64,
    pub max_uses: Option<f64>,
    pub used_count: f64,
    pub applicable_product_id: Option<String>,
    pub starts_at: Option<String>,
    pub expires_at: Option<String>,
    pub is_active: bool,
}

fn opt_str(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string)
}

impl Voucher {
    pub fn from_row(v: &Value) -> Option<Self> {
        if !v.is_object() {
            return None;
        }
        Some(Self {
            id: opt_str(v, "id").unwrap_or_default(),
            code: opt_str(v, "code").unwrap_or_default(),
            discount_type: opt_str(v, "discount_type").unwrap_or_else(|| "fixed".into()),
            discount_value: num(&v["discount_value"]),
            max_discount_amount: opt_num(&v["max_discount_amount"]),
            min_order_amount: num(&v["min_order_amount"]),
            max_uses: opt_num(&v["max_uses"]),
            used_count: num(&v["used_count"]),
            applicable_product_id: opt_str(v, "applicable_product_id"),
            starts_at: opt_str(v, "starts_at"),
            expires_at: opt_str(v, "expires_at"),
            is_active: v["is_active"].as_bool().unwrap_or(false),
        })
    }
}

fn parse_time(s: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s)
        .map(|d| d.with_timezone(&Utc))
        .ok()
        .or_else(|| {
            // PostgREST timestamptz: "2026-01-01T00:00:00+00:00" (rfc3339) or with a space
            DateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S%.f%#z").map(|d| d.with_timezone(&Utc)).ok()
        })
}

/// `Err(reason)` when the voucher can't be used.
pub fn validate_voucher_eligibility(v: &Voucher, subtotal: f64, product_id: &str, now: DateTime<Utc>) -> Result<(), String> {
    if !v.is_active {
        return Err("Voucher tidak aktif.".into());
    }
    if let Some(start) = v.starts_at.as_deref().and_then(parse_time)
        && start > now
    {
        return Err("Periode voucher belum dimulai.".into());
    }
    if let Some(end) = v.expires_at.as_deref().and_then(parse_time)
        && end < now
    {
        return Err("Voucher sudah kadaluarsa.".into());
    }
    if let Some(max) = v.max_uses
        && v.used_count >= max
    {
        return Err("Kuota penggunaan voucher sudah habis.".into());
    }
    if let Some(pid) = v.applicable_product_id.as_deref()
        && pid != product_id
    {
        return Err("Voucher tidak berlaku untuk produk ini.".into());
    }
    if subtotal < v.min_order_amount {
        let min = format_idr(v.min_order_amount).replace("Rp\u{a0}", "");
        return Err(format!("Minimal belanja Rp{min} untuk memakai voucher ini."));
    }
    Ok(())
}

pub fn calculate_voucher_discount(v: &Voucher, subtotal: f64) -> f64 {
    if subtotal <= 0.0 {
        return 0.0;
    }
    let mut discount = if v.discount_type == "percentage" {
        let d = ((subtotal * v.discount_value) / 100.0).floor();
        match v.max_discount_amount {
            Some(cap) => d.min(cap),
            None => d,
        }
    } else {
        v.discount_value
    };
    discount = discount.min(subtotal);
    discount.max(0.0)
}

#[derive(Debug, Clone, Default)]
pub struct PriceProduct {
    pub id: String,
    pub product_type: String,
    pub price: f64,
    pub is_pay_what_you_want: bool,
    pub min_price: f64,
    pub order_bump_price: Option<f64>,
}

impl PriceProduct {
    pub fn from_row(v: &Value) -> Self {
        Self {
            id: opt_str(v, "id").unwrap_or_default(),
            product_type: opt_str(v, "type").unwrap_or_default(),
            price: num(&v["price"]),
            is_pay_what_you_want: v["is_pay_what_you_want"].as_bool().unwrap_or(false),
            min_price: num(&v["min_price"]),
            order_bump_price: opt_num(&v["order_bump_price"]),
        }
    }
}

pub struct PriceInput<'a> {
    pub product: &'a PriceProduct,
    /// `price_override` of the chosen variant (outer None = no variant).
    pub variant_price_override: Option<Option<f64>>,
    pub quantity: f64,
    pub custom_amount: Option<f64>,
    pub include_order_bump: bool,
    /// Price of the order-bump product, when one was found.
    pub order_bump_product_price: Option<f64>,
    pub voucher: Option<&'a Voucher>,
    pub shipping_cost: f64,
    pub now: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PriceResult {
    pub unit_price: f64,
    pub main_subtotal: f64,
    pub order_bump_amount: f64,
    pub subtotal: f64,
    pub discount_amount: f64,
    pub shipping_cost: f64,
    pub total_amount: f64,
}

pub fn calculate_checkout_pricing(input: &PriceInput) -> PriceResult {
    let q = if input.quantity.is_finite() && input.quantity > 0.0 { input.quantity.floor() } else { 1.0 };
    let safe_qty = q.max(1.0);
    let p = input.product;

    let mut unit_price = p.price;
    match input.variant_price_override {
        Some(Some(override_price)) => unit_price = override_price,
        _ => {
            if (p.is_pay_what_you_want || p.product_type == "donation") && input.custom_amount.is_some() {
                let min = p.min_price.max(0.0);
                unit_price = min.max(input.custom_amount.unwrap_or(0.0).floor());
            }
        }
    }

    let main_subtotal = unit_price * safe_qty;
    let order_bump_amount = match (input.include_order_bump, input.order_bump_product_price) {
        (true, Some(bump_price)) => p.order_bump_price.unwrap_or(bump_price),
        _ => 0.0,
    };
    let subtotal = main_subtotal + order_bump_amount;

    let discount_amount = match input.voucher {
        Some(v) if validate_voucher_eligibility(v, subtotal, &p.id, input.now).is_ok() => calculate_voucher_discount(v, subtotal),
        _ => 0.0,
    };

    let shipping_cost = if p.product_type == "physical" { input.shipping_cost.max(0.0) } else { 0.0 };
    let total_amount = (subtotal - discount_amount + shipping_cost).max(0.0);

    PriceResult { unit_price, main_subtotal, order_bump_amount, subtotal, discount_amount, shipping_cost, total_amount }
}

pub fn calculate_affiliate_commission(net_product_amount: f64, commission_pct: f64) -> f64 {
    if net_product_amount <= 0.0 || commission_pct <= 0.0 {
        return 0.0;
    }
    ((net_product_amount * commission_pct) / 100.0).floor()
}

fn parse_minutes(hhmm: &str) -> i64 {
    let mut it = hhmm.split(':');
    let h = it.next().and_then(|s| s.trim().parse::<i64>().ok()).unwrap_or(0);
    let m = it.next().and_then(|s| s.trim().parse::<i64>().ok()).unwrap_or(0);
    h * 60 + m
}

fn format_minutes(total: i64) -> String {
    format!("{:02}:{:02}", total / 60, total % 60)
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct TimeSlot {
    pub start: String,
    pub end: String,
    pub available: bool,
}

/// Slots of `duration` minutes separated by `buffer` minutes. `booked_start_times` are compared
/// as `HH:MM` (Postgres `time` values like `10:15:00` are normalized).
pub fn generate_appointment_slots(
    start_time: &str,
    end_time: &str,
    duration_minutes: i64,
    buffer_minutes: i64,
    booked_start_times: &[String],
) -> Vec<TimeSlot> {
    let start = parse_minutes(start_time);
    let end = parse_minutes(end_time);
    let duration = duration_minutes.max(15);
    let step = duration + buffer_minutes.max(0);
    let booked: HashSet<String> = booked_start_times.iter().map(|t| t.chars().take(5).collect()).collect();
    let mut slots = vec![];
    let mut cur = start;
    while cur + duration <= end {
        let s = format_minutes(cur);
        slots.push(TimeSlot { available: !booked.contains(&s), end: format_minutes(cur + duration), start: s });
        cur += step;
    }
    slots
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_voucher() -> Voucher {
        Voucher {
            id: "v1".into(),
            code: "HEMAT20".into(),
            discount_type: "percentage".into(),
            discount_value: 20.0,
            max_discount_amount: Some(50000.0),
            min_order_amount: 100000.0,
            max_uses: Some(10.0),
            used_count: 2.0,
            is_active: true,
            ..Default::default()
        }
    }

    fn input<'a>(p: &'a PriceProduct) -> PriceInput<'a> {
        PriceInput {
            product: p,
            variant_price_override: None,
            quantity: 1.0,
            custom_amount: None,
            include_order_bump: false,
            order_bump_product_price: None,
            voucher: None,
            shipping_cost: 0.0,
            now: Utc::now(),
        }
    }

    #[test]
    fn main_plus_bump_plus_capped_percentage_voucher() {
        let p = PriceProduct { id: "p1".into(), product_type: "course".into(), price: 300000.0, order_bump_price: Some(50000.0), ..Default::default() };
        let v = base_voucher();
        let r = calculate_checkout_pricing(&PriceInput { include_order_bump: true, order_bump_product_price: Some(100000.0), voucher: Some(&v), ..input(&p) });
        assert_eq!(r.subtotal, 350000.0);
        assert_eq!(r.order_bump_amount, 50000.0);
        assert_eq!(r.discount_amount, 50000.0);
        assert_eq!(r.total_amount, 300000.0);
    }

    #[test]
    fn enforces_min_price_on_donation() {
        let p = PriceProduct { id: "don1".into(), product_type: "donation".into(), price: 25000.0, is_pay_what_you_want: true, min_price: 15000.0, order_bump_price: None };
        let r = calculate_checkout_pricing(&PriceInput { custom_amount: Some(5000.0), ..input(&p) });
        assert_eq!(r.unit_price, 15000.0);
        assert_eq!(r.total_amount, 15000.0);
    }

    #[test]
    fn shipping_only_for_physical_and_variant_price() {
        let p = PriceProduct { id: "phys1".into(), product_type: "physical".into(), price: 150000.0, ..Default::default() };
        let r = calculate_checkout_pricing(&PriceInput { variant_price_override: Some(Some(200000.0)), quantity: 2.0, shipping_cost: 20000.0, ..input(&p) });
        assert_eq!(r.main_subtotal, 400000.0);
        assert_eq!(r.shipping_cost, 20000.0);
        assert_eq!(r.total_amount, 420000.0);

        let digital = PriceProduct { product_type: "digital".into(), price: 1000.0, ..Default::default() };
        assert_eq!(calculate_checkout_pricing(&PriceInput { shipping_cost: 20000.0, ..input(&digital) }).shipping_cost, 0.0);
    }

    #[test]
    fn rejects_expired_or_exhausted_vouchers() {
        let now = DateTime::parse_from_rfc3339("2026-11-23T00:00:00Z").unwrap().with_timezone(&Utc);
        let expired = Voucher { expires_at: Some("2020-01-01T00:00:00Z".into()), ..base_voucher() };
        assert!(validate_voucher_eligibility(&expired, 200000.0, "p1", now).is_err());
        let pg_expired = Voucher { expires_at: Some("2020-01-01T00:00:00+00:00".into()), ..base_voucher() };
        assert!(validate_voucher_eligibility(&pg_expired, 200000.0, "p1", now).is_err());
        let exhausted = Voucher { max_uses: Some(5.0), used_count: 5.0, ..base_voucher() };
        assert_eq!(validate_voucher_eligibility(&exhausted, 200000.0, "p1", now).unwrap_err(), "Kuota penggunaan voucher sudah habis.");
        let min = validate_voucher_eligibility(&base_voucher(), 50000.0, "p1", now).unwrap_err();
        assert_eq!(min, "Minimal belanja Rp100.000 untuk memakai voucher ini.");
        let other = Voucher { applicable_product_id: Some("p9".into()), ..base_voucher() };
        assert!(validate_voucher_eligibility(&other, 200000.0, "p1", now).is_err());
        assert!(validate_voucher_eligibility(&base_voucher(), 200000.0, "p1", now).is_ok());
    }

    #[test]
    fn fixed_discount_never_exceeds_subtotal() {
        let v = Voucher { discount_type: "fixed".into(), discount_value: 80000.0, ..base_voucher() };
        assert_eq!(calculate_voucher_discount(&v, 50000.0), 50000.0);
        assert_eq!(calculate_voucher_discount(&v, 0.0), 0.0);
    }

    #[test]
    fn affiliate_commission() {
        assert_eq!(calculate_affiliate_commission(250000.0, 25.0), 62500.0);
        assert_eq!(calculate_affiliate_commission(0.0, 25.0), 0.0);
        assert_eq!(calculate_affiliate_commission(99999.0, 10.0), 9999.0);
    }

    #[test]
    fn appointment_slots() {
        let slots = generate_appointment_slots("09:00", "12:00", 60, 15, &["10:15".into()]);
        assert_eq!(
            slots,
            vec![
                TimeSlot { start: "09:00".into(), end: "10:00".into(), available: true },
                TimeSlot { start: "10:15".into(), end: "11:15".into(), available: false },
            ]
        );
        // Postgres `time` columns come back as HH:MM:SS
        let pg = generate_appointment_slots("09:00:00", "11:00:00", 60, 0, &["10:00:00".into()]);
        assert_eq!(pg.len(), 2);
        assert!(!pg[1].available);
    }

    #[test]
    fn voucher_from_row_reads_numeric_strings() {
        let v = Voucher::from_row(&serde_json::json!({ "id": "v", "code": "X", "discount_type": "percentage", "discount_value": "10.00", "min_order_amount": 0, "max_uses": null, "used_count": 3, "is_active": true })).unwrap();
        assert_eq!(v.discount_value, 10.0);
        assert_eq!(v.max_uses, None);
    }
}
