//! What a paid order unlocks, for the tokenized access page (port of
//! `src/lib/order-access-data.ts`). Two round-trips: order+items, then per-type lookups in parallel.

use std::collections::{HashMap, HashSet};

use serde_json::{Value, json};

use crate::order_token::verify_access_token;
use crate::state::SharedState;
use crate::supabase::{Key, Supabase};

fn s(v: &Value) -> Option<String> {
    v.as_str().filter(|x| !x.trim().is_empty()).map(str::to_string)
}

fn text(v: &Value) -> String {
    match v {
        Value::String(x) => x.clone(),
        Value::Null => "null".into(),
        other => other.to_string(),
    }
}

async fn rows_if(cond: bool, q: impl std::future::Future<Output = crate::supabase::PgResult<Vec<Value>>>) -> Vec<Value> {
    if cond { q.await.unwrap_or_default() } else { vec![] }
}

/// `OrderAccessData` (camelCase like the TS) or None for a forged token / unpaid order.
pub async fn load_order_access(state: &SharedState, token: &str) -> Option<Value> {
    let order_number = verify_access_token(token)?;
    let db: &Supabase = state.supa.as_ref()?;

    let order = db
        .from("orders", Key::Service)
        .select("id, order_number, buyer_name, buyer_email, payment_status, paid_at, shipping_status, shipping_courier, shipping_tracking_number, order_items(product_id, product_title, product_type)")
        .eq("order_number", &order_number)
        .maybe_single()
        .fetch()
        .await
        .ok()?;
    if order["payment_status"].as_str() != Some("paid") {
        return None;
    }
    let order_id = text(&order["id"]);
    let rows: Vec<Value> = order["order_items"].as_array().cloned().unwrap_or_default();
    let ptype = |r: &Value| r["product_type"].as_str().unwrap_or("").to_string();
    let pid = |r: &Value| text(&r["product_id"]);

    let mut seen = HashSet::new();
    let product_ids: Vec<String> = rows.iter().map(pid).filter(|id| seen.insert(id.clone())).collect();
    let digital_ids: Vec<String> = rows.iter().filter(|r| ptype(r) == "digital").map(pid).collect();
    let ebook_product_ids: Vec<String> =
        rows.iter().filter(|r| matches!(ptype(r).as_str(), "digital" | "membership")).map(pid).collect();
    let has = |t: &str| rows.iter().any(|r| ptype(r) == t);

    let (products, assets, bookings, tickets, memberships, ebooks) = tokio::join!(
        rows_if(!product_ids.is_empty(), db.from("products", Key::Service).select("id, slug, metadata").in_list("id", &product_ids).rows()),
        rows_if(
            !digital_ids.is_empty(),
            db.from("product_digital_assets", Key::Service)
                .select("id, product_id, title, asset_type, license_key_value, sort_order")
                .in_list("product_id", &digital_ids)
                .order("sort_order.asc")
                .rows()
        ),
        rows_if(
            has("appointment"),
            db.from("appointment_bookings", Key::Service)
                .select("product_id, booking_date, start_time, end_time, meeting_link, status")
                .eq("order_id", &order_id)
                .rows()
        ),
        rows_if(has("event"), db.from("event_tickets", Key::Service).select("product_id, ticket_code, status").eq("order_id", &order_id).rows()),
        rows_if(
            has("membership"),
            db.from("membership_subscriptions", Key::Service).select("product_id, status, expires_at").eq("order_id", &order_id).rows()
        ),
        rows_if(
            !ebook_product_ids.is_empty(),
            db.from("product_ebooks", Key::Service)
                .select("product_id, sort_order, ebooks!inner(id, title, status)")
                .in_list("product_id", &ebook_product_ids)
                .eq("ebooks.status", "published")
                .order("sort_order.asc")
                .rows()
        ),
    );

    let mut ebooks_by_product: HashMap<String, Vec<Value>> = HashMap::new();
    for row in &ebooks {
        let eb = match &row["ebooks"] {
            Value::Array(a) => a.first().cloned().unwrap_or(Value::Null),
            other => other.clone(),
        };
        if !eb.is_object() {
            continue;
        }
        ebooks_by_product.entry(text(&row["product_id"])).or_default().push(json!({ "id": eb["id"], "title": eb["title"] }));
    }
    let products: HashMap<String, Value> = products.into_iter().map(|p| (text(&p["id"]), p)).collect();

    let items: Vec<Value> = rows
        .iter()
        .map(|row| {
            let product_id = pid(row);
            let t = ptype(row);
            let product = products.get(&product_id);
            let meta = product.map(|p| p["metadata"].clone()).filter(Value::is_object).unwrap_or_else(|| json!({}));
            let mut item = json!({
                "productId": product_id,
                "title": row["product_title"],
                "type": t,
                "assets": [],
                "ebooks": ebooks_by_product.get(&product_id).cloned().unwrap_or_default(),
                "tickets": [],
            });
            match t.as_str() {
                "digital" => {
                    item["deliveryNote"] = json!(s(&meta["delivery_note"]));
                    item["assets"] = Value::Array(
                        assets
                            .iter()
                            .filter(|a| text(&a["product_id"]) == product_id)
                            .map(|a| {
                                let kind = a["asset_type"].as_str().unwrap_or("");
                                json!({
                                    "id": text(&a["id"]),
                                    "title": text(&a["title"]),
                                    "kind": kind,
                                    "licenseKey": if kind == "license_key" { s(&a["license_key_value"]) } else { None },
                                })
                            })
                            .collect(),
                    );
                }
                "course" => {
                    item["courseSlug"] = product.and_then(|p| p["slug"].as_str()).map(Value::from).unwrap_or(Value::Null);
                }
                "appointment" => {
                    let b = bookings.iter().find(|x| text(&x["product_id"]) == product_id);
                    item["booking"] = match b {
                        Some(b) => json!({
                            "date": text(&b["booking_date"]),
                            "start": text(&b["start_time"]).chars().take(5).collect::<String>(),
                            "end": text(&b["end_time"]).chars().take(5).collect::<String>(),
                            "meetingLink": s(&b["meeting_link"]).or_else(|| s(&meta["meeting_link"])),
                            "status": text(&b["status"]),
                        }),
                        None => Value::Null,
                    };
                }
                "event" => {
                    item["tickets"] = Value::Array(
                        tickets
                            .iter()
                            .filter(|x| text(&x["product_id"]) == product_id)
                            .map(|x| json!({ "code": text(&x["ticket_code"]), "status": text(&x["status"]) }))
                            .collect(),
                    );
                    item["event"] = json!({
                        "date": s(&meta["event_date"]),
                        "location": s(&meta["event_location"]),
                        "meetingUrl": s(&meta["event_meeting_url"]),
                    });
                }
                "membership" => {
                    let m = memberships.iter().find(|x| text(&x["product_id"]) == product_id);
                    item["membership"] = json!({
                        "status": m.and_then(|m| m["status"].as_str()).unwrap_or("active"),
                        "expiresAt": m.and_then(|m| s(&m["expires_at"])),
                        "communityLink": s(&meta["community_link"]),
                    });
                }
                "physical" => {
                    item["shipping"] = json!({
                        "status": order["shipping_status"].as_str().unwrap_or("processing"),
                        "courier": order["shipping_courier"],
                        "tracking": order["shipping_tracking_number"],
                    });
                }
                _ => {}
            }
            item
        })
        .collect();

    Some(json!({
        "orderNumber": order["order_number"],
        "buyerName": order["buyer_name"],
        "buyerEmail": order["buyer_email"],
        "paidAt": order["paid_at"],
        "items": items,
    }))
}

pub struct AccessAsset {
    pub asset_type: String,
    pub storage_path: Option<String>,
    pub external_url: Option<String>,
}

/// Confirms an asset belongs to a digital product in this paid order.
pub async fn resolve_access_asset(state: &SharedState, token: &str, asset_id: &str) -> Option<AccessAsset> {
    let order_number = verify_access_token(token)?;
    let db = state.supa.as_ref()?;
    let (order, asset) = tokio::join!(
        db.from("orders", Key::Service)
            .select("payment_status, order_items(product_id)")
            .eq("order_number", &order_number)
            .maybe_single()
            .fetch(),
        db.from("product_digital_assets", Key::Service)
            .select("product_id, asset_type, storage_path, external_url")
            .eq("id", asset_id)
            .maybe_single()
            .fetch(),
    );
    let (order, asset) = (order.ok()?, asset.ok()?);
    if order["payment_status"].as_str() != Some("paid") || !asset.is_object() {
        return None;
    }
    let owned = order["order_items"]
        .as_array()
        .map(|items| items.iter().any(|i| i["product_id"] == asset["product_id"]))
        .unwrap_or(false);
    if !owned {
        return None;
    }
    Some(AccessAsset {
        asset_type: asset["asset_type"].as_str().unwrap_or("").to_string(),
        storage_path: s(&asset["storage_path"]),
        external_url: s(&asset["external_url"]),
    })
}
