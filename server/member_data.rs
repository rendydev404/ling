//! Member-area reads (port of `src/lib/member-data.ts`). All queries run with the member's own
//! access token so RLS scopes rows exactly as in the Next.js app.

use std::collections::HashMap;

use serde_json::{Value, json};

use crate::supabase::{Key, Supabase};

/// PostgREST embeds come back as an object, an array, or null.
fn one(v: Option<&Value>) -> Option<&Value> {
    match v? {
        Value::Array(a) => a.first(),
        Value::Null => None,
        other => Some(other),
    }
}

fn str_of<'a>(v: Option<&'a Value>, k: &str) -> Option<&'a str> {
    v?.get(k)?.as_str()
}

/// JSON number for a Postgres numeric/bigint that may arrive as a string; whole numbers stay
/// integers so the JSON matches what JavaScript's `Number(...)` would serialise.
pub fn num(v: Option<&Value>) -> Option<Value> {
    let f = match v? {
        Value::Number(n) => return Some(Value::Number(n.clone())),
        Value::String(s) => s.trim().parse::<f64>().ok()?,
        _ => return None,
    };
    Some(f64_json(f))
}

pub fn f64_json(f: f64) -> Value {
    if f.fract() == 0.0 && f.abs() < 9.0e15 {
        json!(f as i64)
    } else {
        json!(f)
    }
}

/// `Number(x)` semantics for amounts: missing/invalid becomes 0.
pub fn num_or_zero(v: Option<&Value>) -> Value {
    num(v).unwrap_or(json!(0))
}

pub fn as_f64(v: Option<&Value>) -> f64 {
    match v {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(Value::String(s)) => s.trim().parse().unwrap_or(0.0),
        _ => 0.0,
    }
}

fn rows(v: Result<Vec<Value>, crate::supabase::PgError>, what: &str) -> Vec<Value> {
    v.unwrap_or_else(|e| {
        eprintln!("[member] {what}: {}", e.message);
        vec![]
    })
}

/// Whole published ebook catalog for this member (owned + locked) in one RPC.
pub async fn get_member_library(db: &Supabase, key: Key) -> Vec<Value> {
    let data = match db.rpc("get_member_library", json!({}), key).await {
        Ok(Value::Array(a)) => a,
        Ok(_) => vec![],
        Err(e) => {
            eprintln!("[member] get_member_library {}", e.message);
            return vec![];
        }
    };
    data.into_iter()
        .map(|mut e| {
            if let Some(obj) = e.as_object_mut() {
                let size = num(obj.get("file_size_bytes")).unwrap_or(Value::Null);
                let price = num(obj.get("buy_price")).unwrap_or(Value::Null);
                obj.insert("file_size_bytes".into(), size);
                obj.insert("buy_price".into(), price);
                if obj.get("bookmarks").is_none_or(Value::is_null) {
                    obj.insert("bookmarks".into(), json!([]));
                }
            }
            e
        })
        .collect()
}

pub async fn get_member_orders(db: &Supabase, key: Key, user_id: &str, limit: usize) -> Vec<Value> {
    let res = db
        .from("orders", key)
        .select(
            "id, order_number, total_amount, payment_status, shipping_status, shipping_courier, shipping_tracking_number, created_at, order_items(product_title)",
        )
        .eq("buyer_user_id", user_id)
        .order("created_at.desc")
        .order("id.desc")
        .limit(limit)
        .rows()
        .await;
    rows(res, "orders")
        .into_iter()
        .map(|o| {
            let items: Vec<Value> = o
                .get("order_items")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|i| i.get("product_title").cloned())
                        .collect()
                })
                .unwrap_or_default();
            json!({
                "id": o.get("id"),
                "order_number": o.get("order_number"),
                "total_amount": num_or_zero(o.get("total_amount")),
                "payment_status": o.get("payment_status"),
                "shipping_status": o.get("shipping_status"),
                "shipping_courier": o.get("shipping_courier"),
                "shipping_tracking_number": o.get("shipping_tracking_number"),
                "created_at": o.get("created_at"),
                "items": items,
            })
        })
        .collect()
}

pub async fn get_member_courses(db: &Supabase, key: Key, user_id: &str) -> Vec<Value> {
    let enroll = db
        .from("course_enrollments", key.clone())
        .select("product_id, products(slug, title, thumbnail_url, course_lessons(count))")
        .eq("user_id", user_id)
        .limit(100)
        .rows();
    let progress = db
        .from("course_lesson_progress", key)
        .select("product_id")
        .eq("user_id", user_id)
        .limit(5000)
        .rows();
    let (enroll, progress) = tokio::join!(enroll, progress);

    let mut done: HashMap<String, u64> = HashMap::new();
    for p in rows(progress, "course progress") {
        if let Some(pid) = p.get("product_id").and_then(Value::as_str) {
            *done.entry(pid.to_string()).or_default() += 1;
        }
    }
    rows(enroll, "enrollments")
        .into_iter()
        .map(|e| {
            let prod = one(e.get("products"));
            let pid = e
                .get("product_id")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let total = prod
                .and_then(|p| one(p.get("course_lessons")))
                .and_then(|c| c.get("count"))
                .and_then(Value::as_u64)
                .unwrap_or(0);
            json!({
                "product_id": e.get("product_id"),
                "slug": str_of(prod, "slug").unwrap_or(""),
                "title": str_of(prod, "title").unwrap_or("Kelas Online"),
                "thumbnail_url": str_of(prod, "thumbnail_url"),
                "total_lessons": total,
                "completed_lessons": done.get(pid).copied().unwrap_or(0),
            })
        })
        .collect()
}

fn hhmm(v: Option<&Value>) -> String {
    let s = match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => "null".into(),
        Some(other) => other.to_string(),
    };
    s.chars().take(5).collect()
}

/// `{ bookings, tickets }`.
pub async fn get_member_schedule(db: &Supabase, key: Key, user_id: &str) -> Value {
    let bookings = db
        .from("appointment_bookings", key.clone())
        .select("id, booking_date, start_time, end_time, meeting_link, status, products(title)")
        .eq("buyer_user_id", user_id)
        .order("booking_date.desc")
        .limit(50)
        .rows();
    let tickets = db
        .from("event_tickets", key)
        .select("id, ticket_code, status, products(title, metadata)")
        .eq("buyer_user_id", user_id)
        .order("created_at.desc")
        .limit(50)
        .rows();
    let (bookings, tickets) = tokio::join!(bookings, tickets);

    let bookings: Vec<Value> = rows(bookings, "bookings")
        .into_iter()
        .map(|b| {
            json!({
                "id": b.get("id"),
                "product_title": str_of(one(b.get("products")), "title").unwrap_or("Sesi 1-on-1"),
                "booking_date": b.get("booking_date"),
                "start_time": hhmm(b.get("start_time")),
                "end_time": hhmm(b.get("end_time")),
                "meeting_link": b.get("meeting_link"),
                "status": b.get("status"),
            })
        })
        .collect();
    let tickets: Vec<Value> = rows(tickets, "tickets")
        .into_iter()
        .map(|t| {
            let prod = one(t.get("products"));
            let meta = prod.and_then(|p| p.get("metadata"));
            let m = |k: &str| {
                meta.and_then(|m| m.get(k))
                    .filter(|v| !v.is_null())
                    .cloned()
                    .unwrap_or(Value::Null)
            };
            json!({
                "id": t.get("id"),
                "product_title": str_of(prod, "title").unwrap_or("Webinar"),
                "ticket_code": t.get("ticket_code"),
                "event_date": m("event_date"),
                "event_location": m("event_location"),
                "event_meeting_url": m("event_meeting_url"),
                "status": t.get("status"),
            })
        })
        .collect();
    json!({ "bookings": bookings, "tickets": tickets })
}

fn is_past(ts: Option<&str>) -> bool {
    let Some(ts) = ts else { return false };
    chrono::DateTime::parse_from_rfc3339(ts)
        .or_else(|_| chrono::DateTime::parse_from_str(ts, "%Y-%m-%d %H:%M:%S%.f%#z"))
        .map(|d| d.timestamp_millis() < chrono::Utc::now().timestamp_millis())
        .unwrap_or(false)
}

pub async fn get_member_memberships(db: &Supabase, key: Key, user_id: &str) -> Vec<Value> {
    let res = db
        .from("membership_subscriptions", key)
        .select("id, status, expires_at, products(title, metadata)")
        .eq("user_id", user_id)
        .order("expires_at.desc")
        .limit(20)
        .rows()
        .await;
    rows(res, "memberships")
        .into_iter()
        .map(|m| {
            let prod = one(m.get("products"));
            let status = m.get("status").and_then(Value::as_str).unwrap_or_default();
            let expired = is_past(m.get("expires_at").and_then(Value::as_str));
            json!({
                "id": m.get("id"),
                "product_title": str_of(prod, "title").unwrap_or("Membership"),
                "status": if expired && status == "active" { "expired" } else { status },
                "expires_at": m.get("expires_at"),
                "community_link": prod.and_then(|p| p.get("metadata")).and_then(|md| md.get("community_link")).filter(|v| !v.is_null()),
            })
        })
        .collect()
}

/// Digital assets of this member's paid products (RLS-filtered), with `product_title`.
pub async fn get_member_digital_assets(db: &Supabase, key: Key) -> Vec<Value> {
    let res = db
        .from("product_digital_assets", key)
        .select("id, title, asset_type, external_url, license_key_value, products(title)")
        .order("sort_order.asc")
        .limit(200)
        .rows()
        .await;
    rows(res, "digital assets")
        .into_iter()
        .map(|mut a| {
            let title = str_of(one(a.get("products")), "title")
                .unwrap_or("Produk Digital")
                .to_string();
            if let Some(obj) = a.as_object_mut() {
                obj.remove("products");
                obj.insert("product_title".into(), Value::String(title));
            }
            a
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_match_javascript_number() {
        assert_eq!(num(Some(&json!("99000"))), Some(json!(99000)));
        assert_eq!(num(Some(&json!("12.5"))), Some(json!(12.5)));
        assert_eq!(num(Some(&json!(7))), Some(json!(7)));
        assert_eq!(num(Some(&Value::Null)), None);
        assert_eq!(num_or_zero(None), json!(0));
    }

    #[test]
    fn embeds_and_times() {
        assert_eq!(one(Some(&json!([{ "a": 1 }]))), Some(&json!({ "a": 1 })));
        assert_eq!(one(Some(&json!(null))), None);
        assert_eq!(hhmm(Some(&json!("09:30:00"))), "09:30");
        assert!(is_past(Some("2000-01-01T00:00:00+00:00")));
        assert!(!is_past(Some("2999-01-01T00:00:00+00:00")));
        assert!(!is_past(None));
    }
}
