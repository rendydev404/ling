//! Admin API (port of `src/app/api/admin/**` and the server-side data of `src/app/admin/**`).
//! Every handler requires `AdminUser` and runs with the service role, like `assertAdminApi`.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use axum::Router;
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use chrono::{Datelike, FixedOffset, Utc};
use reqwest::Method;
use serde::Serialize;
use serde_json::{Map, Value, json};

use self::validate::*;
use crate::auth::AdminUser;
use crate::drive;
use crate::ebook_files::forget_ebook_files;
use crate::error::{ApiError, ApiResult};
use crate::http::private_json;
use crate::member_data::{as_f64, f64_json, num_or_zero};
use crate::product_delete::{DeleteResult, SupabaseProducts, delete_product};
use crate::state::SharedState;
use crate::supabase::{Key, PgError, Query as Pg, Supabase};
use crate::{midtrans, payment_channels, storefront, utils, webhooks_out};

const PRODUCT_COLS: &str = "id, slug, type, title, short_description, description, thumbnail_url, gallery_urls, price, compare_at_price, is_pay_what_you_want, min_price, status, is_featured, stock_quantity, order_bump_product_id, order_bump_price, order_bump_headline, affiliate_enabled, affiliate_commission_pct, metadata, created_at, updated_at";
const VOUCHER_COLS: &str = "id, code, discount_type, discount_value, max_discount_amount, min_order_amount, max_uses, used_count, applicable_product_id, starts_at, expires_at, is_active, created_at";
const WEBHOOK_COLS: &str = "id, name, target_url, secret_key, events, is_active, created_at";
const ORDER_COLS: &str = "id, order_number, midtrans_order_id, buyer_user_id, buyer_name, buyer_email, buyer_phone, voucher_id, voucher_code, affiliate_id, subtotal, discount_amount, shipping_cost, total_amount, payment_status, payment_method, midtrans_snap_token, midtrans_redirect_url, shipping_address, shipping_courier, shipping_tracking_number, shipping_status, buyer_note, paid_at, created_at";
const AFFILIATE_COLS: &str = "id, referral_code, status, total_clicks, total_conversions, total_earned, total_paid_out, created_at";
pub(crate) const GRANT_COLS: &str = "id, email, user_id, ebook_id, note, expires_at, created_at";
pub(crate) const ADMIN_EBOOK_COLS: &str = "id, title, author, description, drive_file_id, cover_drive_file_id, mime_type, file_size_bytes, page_count, status, created_at, updated_at, product_ebooks(product_id)";

const COVER_BUCKET: &str = "public-media";
const MAX_COVER_BYTES: usize = 5 * 1024 * 1024;
const DRIVE_THUMB_PREFIX: &str = "drive-thumb:";
const NIL_UUID: &str = "00000000-0000-0000-0000-000000000000";

pub fn routes() -> Router<SharedState> {
    Router::new()
        // Reads (one per old admin page).
        .route("/admin/shell", get(shell))
        .route("/admin/overview", get(overview))
        .route("/admin/analytics", get(analytics))
        .route("/admin/affiliates", get(affiliates))
        .route("/admin/builder", get(builder))
        .route("/admin/integrations", get(integrations))
        // Reads + writes.
        .route("/admin/blocks", put(put_blocks))
        .route("/admin/orders", get(list_orders).patch(patch_order))
        .route(
            "/admin/payment-methods/detect",
            post(detect_payment_methods),
        )
        .route(
            "/admin/products",
            get(list_products)
                .post(create_product)
                .put(update_product)
                .delete(remove_product),
        )
        .route(
            "/admin/products/cover",
            post(upload_cover).layer(DefaultBodyLimit::max(MAX_COVER_BYTES + 512 * 1024)),
        )
        .route("/admin/settings", put(put_settings).patch(patch_settings))
        .route(
            "/admin/vouchers",
            get(list_vouchers)
                .post(create_voucher)
                .delete(remove_voucher),
        )
        .route(
            "/admin/webhooks",
            post(create_webhook).delete(remove_webhook),
        )
        .route("/admin/webhooks/test", post(test_webhook))
        .route(
            "/admin/ebooks",
            get(list_ebooks)
                .post(create_ebook)
                .put(update_ebook)
                .delete(remove_ebook),
        )
        .route(
            "/admin/ebooks/grants",
            post(create_grants).delete(remove_grants),
        )
        .route(
            "/admin/ebooks/upload",
            get(drive_thumb_preview).post(inspect_drive_link),
        )
}

// ---------------------------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------------------------

/// Request validation helpers (zod equivalents) shared by the route modules of this area.
pub(crate) mod validate {
    use std::sync::LazyLock;

    use axum::http::StatusCode;
    use axum::response::{IntoResponse, Response};
    use regex::Regex;
    use serde_json::{Map, Value};

    use crate::error::ApiError;
    use crate::http::private_json;

    pub type Obj = Map<String, Value>;

    /// A field that may be missing (`Absent`), explicitly `null`, or a value.
    #[derive(Debug, Clone, PartialEq)]
    pub enum Opt<T> {
        Absent,
        Null,
        Val(T),
    }

    impl<T> Opt<T> {
        pub fn into_option(self) -> Option<T> {
            match self {
                Opt::Val(v) => Some(v),
                _ => None,
            }
        }
        pub fn is_absent(&self) -> bool {
            matches!(self, Opt::Absent)
        }
    }

    impl<T: Into<Value>> Opt<T> {
        /// Writes the field into `out` unless absent (null stays null).
        pub fn put(self, out: &mut Obj, key: &str) {
            match self {
                Opt::Absent => {}
                Opt::Null => {
                    out.insert(key.into(), Value::Null);
                }
                Opt::Val(v) => {
                    out.insert(key.into(), v.into());
                }
            }
        }
    }

    pub type VResult<T> = Result<T, String>;

    pub fn bad(k: &str) -> String {
        format!("Kolom {k} tidak valid.")
    }

    /// Parses a JSON body; an empty or invalid body is `None`.
    pub fn parse_json(body: &[u8]) -> Option<Value> {
        if body.iter().all(u8::is_ascii_whitespace) {
            return None;
        }
        serde_json::from_slice(body).ok()
    }

    /// The body as a JSON object, or 400 with `msg`.
    pub fn body_object(body: &[u8], msg: &str) -> Result<Obj, ApiError> {
        match parse_json(body) {
            Some(Value::Object(o)) => Ok(o),
            _ => Err(ApiError::bad_request(msg)),
        }
    }

    pub fn string(o: &Obj, k: &str, min: usize, max: usize, trim: bool) -> VResult<Opt<String>> {
        match o.get(k) {
            None => Ok(Opt::Absent),
            Some(Value::Null) => Ok(Opt::Null),
            Some(Value::String(s)) => {
                let s = if trim {
                    s.trim().to_string()
                } else {
                    s.clone()
                };
                let n = s.encode_utf16().count();
                if n < min || n > max {
                    Err(bad(k))
                } else {
                    Ok(Opt::Val(s))
                }
            }
            Some(_) => Err(bad(k)),
        }
    }

    pub fn number(o: &Obj, k: &str, int: bool, ok: impl Fn(f64) -> bool) -> VResult<Opt<f64>> {
        match o.get(k) {
            None => Ok(Opt::Absent),
            Some(Value::Null) => Ok(Opt::Null),
            Some(Value::Number(n)) => {
                let f = n.as_f64().ok_or_else(|| bad(k))?;
                if (int && f.fract() != 0.0) || !ok(f) {
                    Err(bad(k))
                } else {
                    Ok(Opt::Val(f))
                }
            }
            Some(_) => Err(bad(k)),
        }
    }

    pub fn boolean(o: &Obj, k: &str) -> VResult<Opt<bool>> {
        match o.get(k) {
            None => Ok(Opt::Absent),
            Some(Value::Null) => Ok(Opt::Null),
            Some(Value::Bool(b)) => Ok(Opt::Val(*b)),
            Some(_) => Err(bad(k)),
        }
    }

    pub fn one_of(o: &Obj, k: &str, allowed: &[&str]) -> VResult<Opt<String>> {
        match string(o, k, 0, usize::MAX, false)? {
            Opt::Val(s) if !allowed.contains(&s.as_str()) => Err(bad(k)),
            other => Ok(other),
        }
    }

    pub fn record(o: &Obj, k: &str) -> VResult<Opt<Obj>> {
        match o.get(k) {
            None => Ok(Opt::Absent),
            Some(Value::Null) => Ok(Opt::Null),
            Some(Value::Object(m)) => Ok(Opt::Val(m.clone())),
            Some(_) => Err(bad(k)),
        }
    }

    pub fn record_list(o: &Obj, k: &str) -> VResult<Opt<Vec<Value>>> {
        match o.get(k) {
            None => Ok(Opt::Absent),
            Some(Value::Null) => Ok(Opt::Null),
            Some(Value::Array(a)) if a.iter().all(Value::is_object) => Ok(Opt::Val(a.clone())),
            Some(_) => Err(bad(k)),
        }
    }

    pub fn uuid_list(o: &Obj, k: &str, max: usize) -> VResult<Opt<Vec<String>>> {
        match o.get(k) {
            None => Ok(Opt::Absent),
            Some(Value::Null) => Ok(Opt::Null),
            Some(Value::Array(a)) if a.len() <= max => a
                .iter()
                .map(|v| {
                    v.as_str()
                        .filter(|s| is_uuid(s))
                        .map(str::to_string)
                        .ok_or_else(|| bad(k))
                })
                .collect::<VResult<Vec<_>>>()
                .map(Opt::Val),
            Some(_) => Err(bad(k)),
        }
    }

    /// Present and non-null.
    pub fn req<T>(v: Opt<T>, k: &str) -> VResult<T> {
        match v {
            Opt::Val(v) => Ok(v),
            _ => Err(bad(k)),
        }
    }

    /// Optional but not nullable.
    pub fn not_null<T>(v: Opt<T>, k: &str) -> VResult<Option<T>> {
        match v {
            Opt::Absent => Ok(None),
            Opt::Null => Err(bad(k)),
            Opt::Val(v) => Ok(Some(v)),
        }
    }

    pub fn is_uuid(s: &str) -> bool {
        s.len() == 36
            && s.char_indices().all(|(i, c)| {
                if matches!(i, 8 | 13 | 18 | 23) {
                    c == '-'
                } else {
                    c.is_ascii_hexdigit()
                }
            })
    }

    static EMAIL_RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^[A-Z0-9_'+\-.]*[A-Z0-9_+\-]@([A-Z0-9][A-Z0-9\-]*\.)+[A-Z]{2,}$").unwrap()
    });

    /// zod's `.email()` rule.
    pub fn is_email(s: &str) -> bool {
        !s.starts_with('.') && !s.contains("..") && EMAIL_RE.is_match(s)
    }

    /// zod's `.url()`: anything `new URL()` accepts.
    #[allow(dead_code)]
    pub fn is_url(s: &str) -> bool {
        url::Url::parse(s).is_ok()
    }

    pub fn is_http_url(s: &str) -> bool {
        url::Url::parse(s).is_ok_and(|u| {
            matches!(u.scheme(), "http" | "https") && u.host_str().is_some_and(|h| !h.is_empty())
        })
    }

    pub fn now_iso() -> String {
        chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
    }

    pub fn with_status(status: StatusCode, body: &Value) -> Response {
        (status, private_json(body)).into_response()
    }

    pub fn created(body: &Value) -> Response {
        with_status(StatusCode::CREATED, body)
    }
}

fn svc(db: &Supabase, table: &str) -> Pg {
    db.from(table, Key::Service)
}

/// Rows, or an empty list (logged) — the old pages rendered empty tables on query errors.
fn rows_or_empty(res: Result<Vec<Value>, PgError>, what: &str) -> Vec<Value> {
    res.unwrap_or_else(|e| {
        eprintln!("[admin] {what}: {}", e.message);
        vec![]
    })
}

fn count_or_zero(res: Result<u64, PgError>, what: &str) -> u64 {
    res.unwrap_or_else(|e| {
        eprintln!("[admin] {what}: {}", e.message);
        0
    })
}

fn bad_req(msg: String) -> ApiError {
    ApiError::bad_request(msg)
}

fn first_row(v: Value) -> Value {
    match v {
        Value::Array(mut a) if !a.is_empty() => a.swap_remove(0),
        Value::Array(_) => Value::Null,
        other => other,
    }
}

fn ok() -> Response {
    private_json(&json!({ "ok": true }))
}

fn query_param<'a>(q: &'a HashMap<String, String>, k: &str) -> Option<&'a str> {
    q.get(k).map(String::as_str).filter(|s| !s.is_empty())
}

// ---------------------------------------------------------------------------------------------
// Admin reads
// ---------------------------------------------------------------------------------------------

/// `{ settings, isDemoMode, isMidtransActive }` — admin layout.
async fn shell(State(state): State<SharedState>, _admin: AdminUser) -> ApiResult<Response> {
    let (settings, is_demo) = storefront::get_store_settings(&state).await?;
    Ok(private_json(
        &json!({ "settings": settings, "isDemoMode": is_demo, "isMidtransActive": midtrans::is_configured() }),
    ))
}

/// Paid-order totals aggregated in Postgres (migration 0004). None when the function is not
/// deployed yet; callers then fall back to summing rows like the old pages did.
struct SalesSummary {
    paid_orders: u64,
    revenue: f64,
    /// (YYYY-MM-DD in WIB, revenue), oldest first.
    days: Vec<(String, f64)>,
}

async fn sales_summary(db: &crate::supabase::Supabase, days: u32) -> Option<SalesSummary> {
    let v = db
        .rpc("admin_sales_summary", json!({ "p_days": days }), Key::Service)
        .await
        .ok()?;
    Some(SalesSummary {
        paid_orders: v.get("paid_orders").and_then(Value::as_u64)?,
        revenue: as_f64(v.get("revenue")),
        days: v
            .get("days")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|d| Some((d.get("day")?.as_str()?.to_string(), as_f64(d.get("revenue")))))
                    .collect()
            })
            .unwrap_or_default(),
    })
}

/// `{ revenue, paidOrders, productCount, pageViews, recentOrders }` — `src/app/admin/page.tsx`.
async fn overview(State(state): State<SharedState>, _admin: AdminUser) -> ApiResult<Response> {
    let db = state.db()?;
    let summary = sales_summary(db, 7);
    let products = svc(db, "products")
        .select("id")
        .is_null("metadata->deleted_at")
        .fetch_count();
    let views = svc(db, "analytics_events")
        .select("id")
        .eq("event_type", "page_view")
        .fetch_count();
    let recent = svc(db, "orders")
        .select(
            "id, order_number, buyer_name, buyer_email, total_amount, payment_status, created_at",
        )
        .order("created_at.desc")
        .limit(8)
        .rows();
    let (summary, products, views, recent) = tokio::join!(summary, products, views, recent);
    let (paid_orders, revenue) = match summary {
        Some(s) => (s.paid_orders, s.revenue),
        None => {
            let paid = rows_or_empty(
                svc(db, "orders").select("total_amount").eq("payment_status", "paid").limit(500).rows().await,
                "paid orders",
            );
            (paid.len() as u64, paid.iter().map(|r| as_f64(r.get("total_amount"))).sum())
        }
    };
    Ok(private_json(&json!({
        "revenue": f64_json(revenue),
        "paidOrders": paid_orders,
        "productCount": count_or_zero(products, "product count"),
        "pageViews": count_or_zero(views, "page views"),
        "recentOrders": rows_or_empty(recent, "recent orders"),
    })))
}

const DAY_LABELS: [&str; 7] = ["Min", "Sen", "Sel", "Rab", "Kam", "Jum", "Sab"];

fn wib() -> FixedOffset {
    FixedOffset::east_opt(7 * 3600).expect("WIB offset")
}

fn wib_date_key(ts: &str) -> Option<String> {
    chrono::DateTime::parse_from_rfc3339(ts)
        .or_else(|_| chrono::DateTime::parse_from_str(ts, "%Y-%m-%d %H:%M:%S%.f%#z"))
        .ok()
        .map(|d| {
            d.with_timezone(&wib())
                .date_naive()
                .format("%Y-%m-%d")
                .to_string()
        })
}

/// 7-day revenue buckets (WIB calendar days), oldest first.
fn last_7_days(rows: &[Value], today: chrono::NaiveDate) -> Vec<Value> {
    let mut days: Vec<(String, &str, f64)> = (0..7)
        .rev()
        .map(|i| {
            let d = today - chrono::Duration::days(i);
            (
                d.format("%Y-%m-%d").to_string(),
                DAY_LABELS[d.weekday().num_days_from_sunday() as usize],
                0.0,
            )
        })
        .collect();
    for row in rows {
        let ts = row
            .get("paid_at")
            .and_then(Value::as_str)
            .or_else(|| row.get("created_at").and_then(Value::as_str));
        if let Some(key) = ts.and_then(wib_date_key)
            && let Some(day) = days.iter_mut().find(|d| d.0 == key)
        {
            day.2 += as_f64(row.get("total_amount"));
        }
    }
    days.into_iter().map(|(key, label, revenue)| json!({ "key": key, "label": label, "revenue": f64_json(revenue) })).collect()
}

/// `{ pageViews, linkClicks, paidOrders, grossRevenue, conversionRate, last7Days }` —
/// `src/app/admin/analytics/page.tsx`.
async fn analytics(State(state): State<SharedState>, _admin: AdminUser) -> ApiResult<Response> {
    let db = state.db()?;
    let views = svc(db, "analytics_events")
        .select("id")
        .eq("event_type", "page_view")
        .fetch_count();
    let clicks = svc(db, "analytics_events")
        .select("id")
        .eq("event_type", "link_click")
        .fetch_count();
    let (views, clicks, summary) = tokio::join!(views, clicks, sales_summary(db, 7));
    let page_views = count_or_zero(views, "page views");
    let today = Utc::now().with_timezone(&wib()).date_naive();
    let (paid_orders, gross, last7) = match summary {
        Some(s) => {
            let last7: Vec<Value> = s
                .days
                .iter()
                .filter_map(|(key, revenue)| {
                    let d = chrono::NaiveDate::parse_from_str(key, "%Y-%m-%d").ok()?;
                    let label = DAY_LABELS[d.weekday().num_days_from_sunday() as usize];
                    Some(json!({ "key": key, "label": label, "revenue": f64_json(*revenue) }))
                })
                .collect();
            (s.paid_orders, s.revenue, last7)
        }
        None => {
            let rows = rows_or_empty(
                svc(db, "orders")
                    .select("total_amount, paid_at, created_at")
                    .eq("payment_status", "paid")
                    .limit(1000)
                    .rows()
                    .await,
                "paid orders",
            );
            let gross = rows.iter().map(|r| as_f64(r.get("total_amount"))).sum();
            (rows.len() as u64, gross, last_7_days(&rows, today))
        }
    };
    let conversion = if page_views > 0 { paid_orders as f64 / page_views as f64 * 100.0 } else { 0.0 };
    Ok(private_json(&json!({
        "pageViews": page_views,
        "linkClicks": count_or_zero(clicks, "link clicks"),
        "paidOrders": paid_orders,
        "grossRevenue": f64_json(gross),
        "conversionRate": format!("{conversion:.2}"),
        "last7Days": last7,
    })))
}

/// `{ affiliates, settings, programEnabled }`.
async fn affiliates(State(state): State<SharedState>, _admin: AdminUser) -> ApiResult<Response> {
    let db = state.db()?;
    let list = svc(db, "affiliates")
        .select(AFFILIATE_COLS)
        .order("total_earned.desc")
        .limit(100)
        .rows();
    let (settings, list) = tokio::join!(storefront::get_store_settings(&state), list);
    let (settings, _) = settings?;
    let affiliates: Vec<Value> = rows_or_empty(list, "affiliates")
        .into_iter()
        .map(|mut a| {
            if let Some(o) = a.as_object_mut() {
                let earned = num_or_zero(o.get("total_earned"));
                let paid = num_or_zero(o.get("total_paid_out"));
                o.insert("total_earned".into(), earned);
                o.insert("total_paid_out".into(), paid);
            }
            a
        })
        .collect();
    let enabled = super::affiliate::program_enabled(&settings);
    Ok(private_json(
        &json!({ "affiliates": affiliates, "settings": settings, "programEnabled": enabled }),
    ))
}

/// `{ settings, blocks, products, isDemoMode }`.
async fn builder(State(state): State<SharedState>, _admin: AdminUser) -> ApiResult<Response> {
    Ok(private_json(
        &storefront::get_storefront_bundle(&state).await?,
    ))
}

/// `{ settings, isDemoMode, webhooks, midtransConfig, configuredMethods, channels, detectedAt }`.
async fn integrations(State(state): State<SharedState>, _admin: AdminUser) -> ApiResult<Response> {
    let db = state.db()?;
    let hooks = svc(db, "outbound_webhooks")
        .select(WEBHOOK_COLS)
        .order("created_at.desc")
        .limit(50)
        .rows();
    let (settings, channel_map, hooks) = tokio::join!(
        storefront::get_store_settings(&state),
        payment_channels::get_channel_map(&state),
        hooks
    );
    let (settings, is_demo) = settings?;
    let field = |k: &str| channel_map.get(k).filter(|v| !v.is_null()).cloned();
    Ok(private_json(&json!({
        "settings": settings,
        "isDemoMode": is_demo,
        "webhooks": rows_or_empty(hooks, "webhooks"),
        "midtransConfig": midtrans::config_summary(&state.cfg.app_url),
        "configuredMethods": midtrans::enabled_payment_methods(),
        "channels": field("channels").unwrap_or_else(|| json!({})),
        "detectedAt": field("detectedAt").unwrap_or(Value::Null),
    })))
}

/// `{ orders }` (latest 100).
async fn list_orders(State(state): State<SharedState>, _admin: AdminUser) -> ApiResult<Response> {
    let db = state.db()?;
    let orders = svc(db, "orders")
        .select(ORDER_COLS)
        .order("created_at.desc")
        .limit(100)
        .rows()
        .await?;
    Ok(private_json(&json!({ "orders": orders })))
}

/// `{ products }` (latest 100, soft-deleted excluded).
async fn list_products(State(state): State<SharedState>, _admin: AdminUser) -> ApiResult<Response> {
    let db = state.db()?;
    let products = svc(db, "products")
        .select(PRODUCT_COLS)
        .is_null("metadata->deleted_at")
        .order("created_at.desc")
        .limit(100)
        .rows()
        .await?;
    Ok(private_json(&json!({ "products": products })))
}

/// `{ vouchers }` (latest 100).
async fn list_vouchers(State(state): State<SharedState>, _admin: AdminUser) -> ApiResult<Response> {
    let db = state.db()?;
    let vouchers = svc(db, "vouchers")
        .select(VOUCHER_COLS)
        .order("created_at.desc")
        .limit(100)
        .rows()
        .await?;
    Ok(private_json(&json!({ "vouchers": vouchers })))
}

/// `{ ebooks, products, grants }`.
async fn list_ebooks(State(state): State<SharedState>, _admin: AdminUser) -> ApiResult<Response> {
    let db = state.db()?;
    let ebooks = svc(db, "ebooks")
        .select(ADMIN_EBOOK_COLS)
        .order("created_at.desc")
        .limit(500)
        .rows();
    let products = svc(db, "products")
        .select("id, title, type, status")
        .in_list("type", &["digital", "membership"])
        .neq("status", "archived")
        .order("created_at.desc")
        .limit(300)
        .rows();
    let grants = svc(db, "ebook_grants")
        .select(GRANT_COLS)
        .order("created_at.desc")
        .limit(1000)
        .rows();
    let (ebooks, products, grants) = tokio::join!(ebooks, products, grants);
    Ok(private_json(&json!({
        "ebooks": rows_or_empty(ebooks, "ebooks"),
        "products": rows_or_empty(products, "ebook products"),
        "grants": rows_or_empty(grants, "ebook grants"),
    })))
}

// ---------------------------------------------------------------------------------------------
// Blocks, orders, payment methods
// ---------------------------------------------------------------------------------------------

const BLOCK_TYPES: &[&str] = &[
    "link", "product", "heading", "text", "image", "video", "divider",
];

fn parse_block(v: &Value, idx: usize) -> VResult<Value> {
    let b = v.as_object().ok_or_else(|| bad("blocks"))?;
    not_null(string(b, "id", 0, usize::MAX, false)?, "id")?;
    let mut row = Obj::new();
    row.insert(
        "type".into(),
        req(one_of(b, "type", BLOCK_TYPES)?, "type")?.into(),
    );
    for k in [
        "title",
        "subtitle",
        "url",
        "image_url",
        "product_id",
        "badge_text",
    ] {
        row.insert(
            k.into(),
            string(b, k, 0, usize::MAX, false)?
                .into_option()
                .map_or(Value::Null, Value::String),
        );
    }
    let layout = not_null(
        one_of(b, "layout_style", &["compact", "featured"])?,
        "layout_style",
    )?;
    row.insert(
        "layout_style".into(),
        layout.unwrap_or_else(|| "compact".into()).into(),
    );
    row.insert(
        "is_active".into(),
        not_null(boolean(b, "is_active")?, "is_active")?
            .unwrap_or(true)
            .into(),
    );
    req(number(b, "sort_order", true, |n| n >= 0.0)?, "sort_order")?;
    row.insert("sort_order".into(), (idx + 1).into());
    row.insert(
        "metadata".into(),
        Value::Object(not_null(record(b, "metadata")?, "metadata")?.unwrap_or_default()),
    );
    Ok(Value::Object(row))
}

/// Replaces every bio block (delete-all then insert, like the old route).
async fn put_blocks(
    State(state): State<SharedState>,
    _admin: AdminUser,
    body: Bytes,
) -> ApiResult<Response> {
    let db = state.db()?;
    let o = body_object(&body, "Data blok tidak valid.")?;
    let blocks = match o.get("blocks") {
        Some(Value::Array(a)) if a.len() <= 100 => a,
        _ => return Err(bad_req(bad("blocks"))),
    };
    let rows = blocks
        .iter()
        .enumerate()
        .map(|(i, b)| parse_block(b, i))
        .collect::<VResult<Vec<_>>>()
        .map_err(bad_req)?;

    svc(db, "bio_blocks").neq("id", NIL_UUID).delete().await?;
    if !rows.is_empty() {
        svc(db, "bio_blocks").insert(Value::Array(rows)).await?;
    }
    storefront::invalidate(&state);
    Ok(ok())
}

async fn patch_order(
    State(state): State<SharedState>,
    _admin: AdminUser,
    body: Bytes,
) -> ApiResult<Response> {
    let db = state.db()?;
    let o = body_object(&body, "Data pesanan tidak valid.")?;
    let parsed = (|| -> VResult<_> {
        let id = req(string(&o, "orderId", 0, usize::MAX, false)?, "orderId")?;
        if !is_uuid(&id) {
            return Err(bad("orderId"));
        }
        let tracking = string(&o, "shipping_tracking_number", 0, 120, false)?.into_option();
        let status = req(
            one_of(
                &o,
                "shipping_status",
                &["processing", "shipped", "delivered"],
            )?,
            "shipping_status",
        )?;
        Ok((id, tracking, status))
    })()
    .map_err(bad_req)?;
    let (id, tracking, status) = parsed;
    svc(db, "orders")
        .eq("id", &id)
        .update(json!({ "shipping_tracking_number": tracking, "shipping_status": status, "updated_at": now_iso() }))
        .await?;
    Ok(ok())
}

/// Re-checks which Midtrans channels are active.
async fn detect_payment_methods(
    State(state): State<SharedState>,
    _admin: AdminUser,
) -> ApiResult<Response> {
    state.db()?;
    if !midtrans::is_configured() {
        return Err(ApiError::bad_request("MIDTRANS_SERVER_KEY belum diatur."));
    }
    let result = payment_channels::detect_payment_channels(&state).await?;
    if result.is_null() {
        return Err(ApiError::internal(
            "Gagal menyimpan hasil. Pastikan migrasi 0002 sudah dijalankan.",
        ));
    }
    Ok(private_json(&json!({
        "ok": true,
        "channels": result.get("channels").cloned().unwrap_or_else(|| json!({})),
        "detectedAt": result.get("detectedAt").cloned().unwrap_or(Value::Null),
    })))
}

// ---------------------------------------------------------------------------------------------
// Products
// ---------------------------------------------------------------------------------------------

const PRODUCT_TYPES: &[&str] = &[
    "digital",
    "course",
    "appointment",
    "event",
    "physical",
    "donation",
    "membership",
];

struct ProductInput {
    id: Option<String>,
    fields: Obj,
    digital_external_url: Option<String>,
}

fn non_negative(n: f64) -> bool {
    n >= 0.0
}

fn parse_product(o: &Obj) -> VResult<ProductInput> {
    let id = not_null(string(o, "id", 0, usize::MAX, false)?, "id")?;
    if id.as_deref().is_some_and(|s| !is_uuid(s)) {
        return Err(bad("id"));
    }
    let mut f = Obj::new();
    f.insert(
        "type".into(),
        req(one_of(o, "type", PRODUCT_TYPES)?, "type")?.into(),
    );
    let title = req(
        string(o, "title", 2, 180, true).map_err(|_| "Judul produk minimal 2 karakter.".to_string())?,
        "title",
    )
    .map_err(|_| "Judul produk minimal 2 karakter.".to_string())?;
    f.insert("title".into(), title.clone().into());
    let raw_slug = string(o, "slug", 0, 180, true)?
        .into_option()
        .unwrap_or_default();
    let mut slug = utils::slugify(&raw_slug);
    if slug.len() < 2 {
        slug = utils::slugify(&title);
    }
    if slug.len() < 2 {
        let rand6: String = uuid::Uuid::new_v4().to_string().chars().take(6).collect();
        slug = format!("produk-{rand6}");
    }
    f.insert("slug".into(), slug.into());
    string(o, "short_description", 0, 400, false)?.put(&mut f, "short_description");
    string(o, "description", 0, 8000, false)?.put(&mut f, "description");
    let thumb = string(o, "thumbnail_url", 0, 2048, true)?;
    if let Opt::Val(t) = &thumb {
        let lower = t.to_ascii_lowercase();
        if !(lower.starts_with("http://") || lower.starts_with("https://") || t.starts_with('/')) {
            return Err("URL cover produk tidak valid".into());
        }
    }
    thumb.put(&mut f, "thumbnail_url");
    f.insert(
        "price".into(),
        f64_json(
            req(number(o, "price", false, non_negative)?, "price")
                .map_err(|_| "Harga produk tidak valid (minimal 0).".to_string())?,
        ),
    );
    number(o, "compare_at_price", false, non_negative)?.put_num(&mut f, "compare_at_price");
    let pwyw =
        not_null(boolean(o, "is_pay_what_you_want")?, "is_pay_what_you_want")?.unwrap_or(false);
    f.insert("is_pay_what_you_want".into(), pwyw.into());
    let min_price =
        not_null(number(o, "min_price", false, non_negative)?, "min_price")?.unwrap_or(0.0);
    f.insert("min_price".into(), f64_json(min_price));
    let status = not_null(
        one_of(o, "status", &["draft", "published", "archived"])?,
        "status",
    )?;
    f.insert(
        "status".into(),
        status.unwrap_or_else(|| "published".into()).into(),
    );
    f.insert(
        "is_featured".into(),
        not_null(boolean(o, "is_featured")?, "is_featured")?
            .unwrap_or(false)
            .into(),
    );
    number(o, "stock_quantity", true, non_negative)
        .map_err(|_| "Stok / kuota harus berupa angka bulat minimal 0.".to_string())?
        .put_num(&mut f, "stock_quantity");
    let bump = string(o, "order_bump_product_id", 0, usize::MAX, false)?;
    if let Opt::Val(b) = &bump
        && !is_uuid(b)
    {
        return Err(bad("order_bump_product_id"));
    }
    bump.put(&mut f, "order_bump_product_id");
    number(o, "order_bump_price", false, non_negative)?.put_num(&mut f, "order_bump_price");
    string(o, "order_bump_headline", 0, 200, false)?.put(&mut f, "order_bump_headline");
    let aff = not_null(boolean(o, "affiliate_enabled")?, "affiliate_enabled")?.unwrap_or(true);
    f.insert("affiliate_enabled".into(), aff.into());
    let pct = not_null(
        number(o, "affiliate_commission_pct", false, |n| {
            (0.0..=90.0).contains(&n)
        })
        .map_err(|_| "Persentase komisi affiliate harus antara 0% sampai 90%.".to_string())?,
        "affiliate_commission_pct",
    )?;
    f.insert(
        "affiliate_commission_pct".into(),
        f64_json(pct.unwrap_or(20.0)),
    );
    f.insert(
        "metadata".into(),
        Value::Object(not_null(record(o, "metadata")?, "metadata")?.unwrap_or_default()),
    );
    let digital_raw = not_null(
        string(o, "digital_external_url", 0, 2048, true)?,
        "digital_external_url",
    )?
    .filter(|u| !u.is_empty());
    let digital = match digital_raw {
        Some(u) => {
            let normalized = if u.contains("://") {
                u
            } else {
                format!("https://{u}")
            };
            if !is_http_url(&normalized) {
                return Err(
                    "Link akses eksternal tidak valid. Gunakan URL seperti https://...".into(),
                );
            }
            Some(normalized)
        }
        None => None,
    };
    Ok(ProductInput {
        id,
        fields: f,
        digital_external_url: digital,
    })
}

trait PutNum {
    fn put_num(self, out: &mut Obj, key: &str);
}

impl PutNum for Opt<f64> {
    fn put_num(self, out: &mut Obj, key: &str) {
        match self {
            Opt::Absent => {}
            Opt::Null => {
                out.insert(key.into(), Value::Null);
            }
            Opt::Val(n) => {
                out.insert(key.into(), f64_json(n));
            }
        }
    }
}

fn product_str<'a>(p: &'a Value, k: &str) -> &'a str {
    p.get(k).and_then(Value::as_str).unwrap_or_default()
}

async fn create_product(
    State(state): State<SharedState>,
    _admin: AdminUser,
    body: Bytes,
) -> ApiResult<Response> {
    let db = state.db()?;
    let o = body_object(&body, "Payload produk tidak valid")?;
    let input = parse_product(&o).map_err(bad_req)?;
    let mut fields = input.fields;
    if let Some(id) = input.id {
        fields.insert("id".into(), id.into());
    }
    let inserted = match svc(db, "products")
        .select(PRODUCT_COLS)
        .insert(Value::Object(fields.clone()))
        .await
    {
        Ok(v) => v,
        Err(e) if e.is("23505") => {
            // Slug collision (including with soft-deleted products): retry once with a short suffix.
            let base_slug = fields
                .get("slug")
                .and_then(Value::as_str)
                .unwrap_or("produk")
                .to_string();
            let suffix: String = uuid::Uuid::new_v4().to_string().chars().take(4).collect();
            fields.insert("slug".into(), format!("{base_slug}-{suffix}").into());
            svc(db, "products")
                .select(PRODUCT_COLS)
                .insert(Value::Object(fields))
                .await
                .map_err(|e2| {
                    eprintln!("[admin-products] create retry: {}", e2.message);
                    if e2.is("23505") {
                        ApiError::conflict("URL Slug sudah dipakai produk lain. Silakan ubah URL Slug.")
                    } else {
                        ApiError::from(e2)
                    }
                })?
        }
        Err(e) => {
            eprintln!("[admin-products] create: {}", e.message);
            return Err(ApiError::from(e));
        }
    };
    let product = first_row(inserted);
    if product.is_null() {
        return Err(ApiError::internal("Insert failed"));
    }
    let (pid, ptype, title) = (
        product_str(&product, "id"),
        product_str(&product, "type"),
        product_str(&product, "title"),
    );

    if ptype == "digital"
        && let Some(url) = &input.digital_external_url
    {
        let asset = json!({ "product_id": pid, "asset_type": "external_url", "title": format!("Akses {title}"), "external_url": url, "sort_order": 1 });
        if let Err(e) = svc(db, "product_digital_assets").insert(asset).await {
            eprintln!("[admin-products] digital asset: {}", e.message);
        }
    }
    if ptype == "appointment" {
        let days: Vec<Value> = (1..=5)
            .map(|day| json!({ "product_id": pid, "day_of_week": day, "start_time": "09:00", "end_time": "17:00", "is_active": true }))
            .collect();
        if let Err(e) = svc(db, "appointment_availability")
            .insert(Value::Array(days))
            .await
        {
            eprintln!("[admin-products] availability: {}", e.message);
        }
    }
    storefront::invalidate(&state);
    Ok(created(&json!({ "product": product })))
}

async fn update_product(
    State(state): State<SharedState>,
    _admin: AdminUser,
    body: Bytes,
) -> ApiResult<Response> {
    let db = state.db()?;
    let invalid = || ApiError::bad_request("Payload produk tidak valid");
    let o = body_object(&body, "Payload produk tidak valid")?;
    let input = parse_product(&o).map_err(bad_req)?;
    let id = input.id.ok_or_else(invalid)?;
    let mut fields = input.fields;
    fields.insert("updated_at".into(), now_iso().into());
    let rows = svc(db, "products")
        .select(PRODUCT_COLS)
        .eq("id", &id)
        .update(Value::Object(fields))
        .await
        .map_err(|e| {
            eprintln!("[admin-products] update: {}", e.message);
            if e.is("23505") {
                ApiError::conflict("URL Slug sudah dipakai produk lain. Silakan ubah URL Slug.")
            } else {
                ApiError::from(e)
            }
        })?;
    let product = rows
        .into_iter()
        .next()
        .ok_or_else(|| ApiError::not_found("Produk tidak ditemukan"))?;
    let (pid, ptype, title) = (
        product_str(&product, "id"),
        product_str(&product, "type"),
        product_str(&product, "title"),
    );

    if ptype == "digital"
        && let Some(url) = &input.digital_external_url
    {
        // Agreed fix: re-saving a product must not duplicate its access link.
        let existing = svc(db, "product_digital_assets")
            .select("id")
            .eq("product_id", pid)
            .eq("external_url", url)
            .limit(1)
            .rows()
            .await
            .unwrap_or_default();
        if existing.is_empty() {
            let asset = json!({ "product_id": pid, "asset_type": "external_url", "title": format!("Link Akses {title}"), "external_url": url, "sort_order": 1 });
            if let Err(e) = svc(db, "product_digital_assets").insert(asset).await {
                eprintln!("[admin-products] digital asset: {}", e.message);
            }
        }
    }
    storefront::invalidate(&state);
    Ok(private_json(&json!({ "product": product })))
}

/// Hard delete, or archive when the product has order history. `{ ok, mode }`.
async fn remove_product(
    State(state): State<SharedState>,
    _admin: AdminUser,
    Query(q): Query<HashMap<String, String>>,
) -> ApiResult<Response> {
    let db = state.db()?;
    let id = query_param(&q, "id").ok_or_else(|| ApiError::bad_request("Missing product id"))?;
    if !is_uuid(id) {
        return Err(ApiError::bad_request("ID produk tidak valid"));
    }
    match delete_product(&SupabaseProducts(db), id).await {
        DeleteResult::Ok { mode, .. } => {
            storefront::invalidate(&state);
            Ok(private_json(&json!({ "ok": true, "mode": mode.as_str() })))
        }
        DeleteResult::Err { status, error } => Err(ApiError::new(
            StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            error,
        )),
    }
}

// ---------------------------------------------------------------------------------------------
// Product cover upload (multipart)
// ---------------------------------------------------------------------------------------------

/// Image type by magic bytes: `(ext, mime)`.
pub(crate) fn detect_image_type(buf: &[u8]) -> Option<(&'static str, &'static str)> {
    if buf.len() < 12 {
        return None;
    }
    if buf.starts_with(&[0xff, 0xd8, 0xff]) {
        return Some(("jpg", "image/jpeg"));
    }
    if buf.starts_with(&[0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]) {
        return Some(("png", "image/png"));
    }
    if &buf[0..4] == b"RIFF" && &buf[8..12] == b"WEBP" {
        return Some(("webp", "image/webp"));
    }
    if &buf[4..8] == b"ftyp" && matches!(&buf[8..12], b"avif" | b"avis" | b"mif1") {
        return Some(("avif", "image/avif"));
    }
    None
}

fn find(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() {
        return None;
    }
    (from..=hay.len() - needle.len())
        .find(|&i| hay[i] == needle[0] && &hay[i..i + needle.len()] == needle)
}

/// Bytes of the multipart file part named `field` (a part with a `filename`, i.e. a File).
pub(crate) fn multipart_file<'a>(
    content_type: &str,
    body: &'a [u8],
    field: &str,
) -> Option<&'a [u8]> {
    let ct = content_type.to_ascii_lowercase();
    if !ct.starts_with("multipart/form-data") {
        return None;
    }
    let idx = ct.find("boundary=")?;
    let raw = &content_type[idx + "boundary=".len()..];
    let boundary = raw.split(';').next()?.trim().trim_matches('"');
    if boundary.is_empty() {
        return None;
    }
    let delim = format!("--{boundary}");
    let next_delim = format!("\r\n--{boundary}");
    let mut pos = find(body, delim.as_bytes(), 0)? + delim.len();
    loop {
        if body.get(pos..pos + 2) == Some(b"--") {
            return None;
        }
        let headers_start = pos + 2; // CRLF after the delimiter
        let headers_end = find(body, b"\r\n\r\n", headers_start)?;
        let headers = String::from_utf8_lossy(body.get(headers_start..headers_end)?).to_string();
        let content_start = headers_end + 4;
        let content_end = find(body, next_delim.as_bytes(), content_start)?;
        let disposition = headers
            .split("\r\n")
            .find(|l| l.to_ascii_lowercase().starts_with("content-disposition:"))
            .unwrap_or("")
            .to_string();
        let is_field = disposition
            .split(';')
            .map(str::trim)
            .any(|p| p == format!("name=\"{field}\"") || p == format!("name={field}"));
        let is_file = disposition
            .split(';')
            .map(str::trim)
            .any(|p| p.to_ascii_lowercase().starts_with("filename"));
        if is_field && is_file {
            return body.get(content_start..content_end);
        }
        pos = content_end + next_delim.len();
    }
}

async fn upload_storage(
    db: &Supabase,
    path: &str,
    bytes: &[u8],
    mime: &str,
) -> Result<(), PgError> {
    db.storage_upload(COVER_BUCKET, path, bytes.to_vec(), mime, "31536000")
        .await
}

/// Creates the public cover bucket with the same limits as the old route.
async fn create_cover_bucket(db: &Supabase) {
    let res = db
        .request(Method::POST, "/storage/v1/bucket", &Key::Service)
        .json(&json!({
            "id": COVER_BUCKET,
            "name": COVER_BUCKET,
            "public": true,
            "file_size_limit": MAX_COVER_BYTES,
            "allowed_mime_types": ["image/jpeg", "image/png", "image/webp", "image/avif"],
        }))
        .send()
        .await;
    if let Err(e) = res {
        eprintln!("[admin-cover] create bucket: {e}");
    }
}

/// `{ url, path }` (201).
async fn upload_cover(
    State(state): State<SharedState>,
    _admin: AdminUser,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<Response> {
    let db = state.db()?;
    let ct = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let file = multipart_file(ct, &body, "file")
        .ok_or_else(|| ApiError::bad_request("File gambar cover tidak ditemukan."))?;
    if file.is_empty() || file.len() > MAX_COVER_BYTES {
        return Err(ApiError::bad_request("Ukuran gambar cover maksimal 5 MB."));
    }
    let (ext, mime) = detect_image_type(file).ok_or_else(|| {
        ApiError::bad_request("Format gambar cover harus JPG, PNG, WebP, atau AVIF.")
    })?;
    let rand8: String = uuid::Uuid::new_v4().to_string().chars().take(8).collect();
    let path = format!(
        "product-covers/{}-{rand8}.{ext}",
        Utc::now().timestamp_millis()
    );

    let mut res = upload_storage(db, &path, file, mime).await;
    if let Err(e) = &res {
        let msg = e.message.to_ascii_lowercase();
        if msg
            .find("bucket")
            .is_some_and(|i| msg[i..].contains("not found"))
        {
            create_cover_bucket(db).await;
            res = upload_storage(db, &path, file, mime).await;
        }
    }
    if let Err(e) = res {
        return Err(ApiError::internal(format!(
            "Gagal mengunggah cover: {}",
            e.message
        )));
    }
    Ok(created(
        &json!({ "url": db.public_object_url(COVER_BUCKET, &path), "path": path }),
    ))
}

// ---------------------------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------------------------

fn parse_settings(o: &Obj) -> VResult<Obj> {
    let mut f = Obj::new();
    f.insert(
        "brand_name".into(),
        req(string(o, "brand_name", 1, 120, false)?, "brand_name")?.into(),
    );
    f.insert(
        "handle".into(),
        req(string(o, "handle", 1, 60, false)?, "handle")?.into(),
    );
    f.insert(
        "tagline".into(),
        not_null(string(o, "tagline", 0, 200, false)?, "tagline")?
            .unwrap_or_default()
            .into(),
    );
    f.insert(
        "bio".into(),
        not_null(string(o, "bio", 0, 600, false)?, "bio")?
            .unwrap_or_default()
            .into(),
    );
    string(o, "avatar_url", 0, usize::MAX, false)?.put(&mut f, "avatar_url");
    if let Some(b) = not_null(boolean(o, "verified_badge")?, "verified_badge")? {
        f.insert("verified_badge".into(), b.into());
    }
    for k in ["theme_config", "seo_config", "pixels_config"] {
        if let Some(r) = not_null(record(o, k)?, k)? {
            f.insert(k.into(), Value::Object(r));
        }
    }
    for k in ["social_links", "shipping_options"] {
        if let Some(r) = not_null(record_list(o, k)?, k)? {
            f.insert(k.into(), Value::Array(r));
        }
    }
    let pct = not_null(
        number(o, "default_affiliate_commission_pct", false, |n| {
            (0.0..=90.0).contains(&n)
        })?,
        "default_affiliate_commission_pct",
    )?;
    if let Some(p) = pct {
        f.insert("default_affiliate_commission_pct".into(), f64_json(p));
    }
    if let Some(b) = not_null(
        boolean(o, "affiliate_auto_approve")?,
        "affiliate_auto_approve",
    )? {
        f.insert("affiliate_auto_approve".into(), b.into());
    }
    Ok(f)
}

async fn put_settings(
    State(state): State<SharedState>,
    _admin: AdminUser,
    body: Bytes,
) -> ApiResult<Response> {
    let db = state.db()?;
    let o = body_object(&body, "Data pengaturan tidak valid.")?;
    let mut fields = parse_settings(&o).map_err(bad_req)?;
    fields.insert("updated_at".into(), now_iso().into());
    svc(db, "store_settings")
        .eq("singleton_key", "primary")
        .update(Value::Object(fields))
        .await?;
    storefront::invalidate(&state);
    Ok(ok())
}

/// Affiliate program toggles. Echoes the accepted fields: `{ ok, ...fields }`.
async fn patch_settings(
    State(state): State<SharedState>,
    _admin: AdminUser,
    body: Bytes,
) -> ApiResult<Response> {
    let db = state.db()?;
    let o = body_object(&body, "Data pengaturan tidak valid.")?;
    let (enabled, auto, pct) = (|| -> VResult<_> {
        Ok((
            not_null(
                boolean(&o, "affiliate_program_enabled")?,
                "affiliate_program_enabled",
            )?,
            not_null(
                boolean(&o, "affiliate_auto_approve")?,
                "affiliate_auto_approve",
            )?,
            not_null(
                number(&o, "default_affiliate_commission_pct", false, |n| {
                    (0.0..=90.0).contains(&n)
                })?,
                "default_affiliate_commission_pct",
            )?,
        ))
    })()
    .map_err(bad_req)?;

    let mut update = Obj::new();
    update.insert("updated_at".into(), now_iso().into());
    let mut echo = Obj::new();
    echo.insert("ok".into(), true.into());
    if let Some(enabled) = enabled {
        let current = svc(db, "store_settings")
            .select("seo_config")
            .eq("singleton_key", "primary")
            .maybe_single()
            .fetch()
            .await?;
        let mut seo = match current.get("seo_config") {
            Some(Value::Object(m)) => m.clone(),
            _ => Map::new(),
        };
        seo.insert("affiliateProgramEnabled".into(), enabled.into());
        update.insert("seo_config".into(), Value::Object(seo));
        echo.insert("affiliate_program_enabled".into(), enabled.into());
    }
    if let Some(auto) = auto {
        update.insert("affiliate_auto_approve".into(), auto.into());
        echo.insert("affiliate_auto_approve".into(), auto.into());
    }
    if let Some(pct) = pct {
        update.insert("default_affiliate_commission_pct".into(), f64_json(pct));
        echo.insert("default_affiliate_commission_pct".into(), f64_json(pct));
    }
    svc(db, "store_settings")
        .eq("singleton_key", "primary")
        .update(Value::Object(update))
        .await?;
    storefront::invalidate(&state);
    Ok(private_json(&Value::Object(echo)))
}

// ---------------------------------------------------------------------------------------------
// Vouchers & webhooks
// ---------------------------------------------------------------------------------------------

fn parse_voucher(o: &Obj) -> VResult<Obj> {
    let mut f = Obj::new();
    let code = req(string(o, "code", 2, 40, false)?, "code")?;
    f.insert("code".into(), code.trim().to_uppercase().into());
    f.insert(
        "discount_type".into(),
        req(
            one_of(o, "discount_type", &["percentage", "fixed"])?,
            "discount_type",
        )?
        .into(),
    );
    f.insert(
        "discount_value".into(),
        f64_json(req(
            number(o, "discount_value", false, |n| n > 0.0)?,
            "discount_value",
        )?),
    );
    number(o, "max_discount_amount", false, non_negative)?.put_num(&mut f, "max_discount_amount");
    let min_order = not_null(
        number(o, "min_order_amount", false, non_negative)?,
        "min_order_amount",
    )?
    .unwrap_or(0.0);
    f.insert("min_order_amount".into(), f64_json(min_order));
    number(o, "max_uses", true, |n| n > 0.0)?.put_num(&mut f, "max_uses");
    string(o, "expires_at", 0, usize::MAX, false)?.put(&mut f, "expires_at");
    f.insert(
        "is_active".into(),
        not_null(boolean(o, "is_active")?, "is_active")?
            .unwrap_or(true)
            .into(),
    );
    Ok(f)
}

async fn create_voucher(
    State(state): State<SharedState>,
    _admin: AdminUser,
    body: Bytes,
) -> ApiResult<Response> {
    let db = state.db()?;
    let o = body_object(&body, "Data voucher tidak valid.")?;
    let fields = parse_voucher(&o).map_err(bad_req)?;
    let voucher = first_row(
        svc(db, "vouchers")
            .select(VOUCHER_COLS)
            .insert(Value::Object(fields))
            .await?,
    );
    storefront::invalidate(&state);
    Ok(created(&json!({ "voucher": voucher })))
}

async fn remove_voucher(
    State(state): State<SharedState>,
    _admin: AdminUser,
    Query(q): Query<HashMap<String, String>>,
) -> ApiResult<Response> {
    let db = state.db()?;
    let id = query_param(&q, "id").ok_or_else(|| ApiError::bad_request("Missing id"))?;
    svc(db, "vouchers").eq("id", id).delete().await?;
    storefront::invalidate(&state);
    Ok(ok())
}

fn parse_webhook(o: &Obj) -> VResult<Obj> {
    let mut f = Obj::new();
    f.insert(
        "name".into(),
        req(string(o, "name", 2, 120, false)?, "name")?.into(),
    );
    let target = req(string(o, "target_url", 0, usize::MAX, false)?, "target_url")?;
    if !is_http_url(&target) {
        return Err(bad("target_url"));
    }
    f.insert("target_url".into(), target.into());
    f.insert(
        "secret_key".into(),
        req(string(o, "secret_key", 4, 120, false)?, "secret_key")?.into(),
    );
    let events = match o.get("events") {
        Some(Value::Array(a)) if !a.is_empty() && a.iter().all(Value::is_string) => a.clone(),
        _ => return Err(bad("events")),
    };
    f.insert("events".into(), Value::Array(events));
    f.insert("is_active".into(), true.into());
    Ok(f)
}

async fn create_webhook(
    State(state): State<SharedState>,
    _admin: AdminUser,
    body: Bytes,
) -> ApiResult<Response> {
    let db = state.db()?;
    let o = body_object(&body, "Data webhook tidak valid.")?;
    let fields = parse_webhook(&o).map_err(bad_req)?;
    let webhook = first_row(
        svc(db, "outbound_webhooks")
            .select(WEBHOOK_COLS)
            .insert(Value::Object(fields))
            .await?,
    );
    Ok(created(&json!({ "webhook": webhook })))
}

async fn remove_webhook(
    State(state): State<SharedState>,
    _admin: AdminUser,
    Query(q): Query<HashMap<String, String>>,
) -> ApiResult<Response> {
    let db = state.db()?;
    let id = query_param(&q, "id").ok_or_else(|| ApiError::bad_request("Missing id"))?;
    svc(db, "outbound_webhooks").eq("id", id).delete().await?;
    Ok(ok())
}

#[derive(Serialize)]
struct TestData {
    order_number: &'static str,
    buyer_name: &'static str,
    buyer_email: &'static str,
    total_amount: u32,
}

#[derive(Serialize)]
struct TestPayload {
    event: &'static str,
    timestamp: String,
    data: TestData,
}

/// Sends a signed sample event. Agreed fix: always admin-only, http(s) targets only.
async fn test_webhook(
    State(state): State<SharedState>,
    _admin: AdminUser,
    body: Bytes,
) -> ApiResult<Response> {
    let invalid = || {
        with_status(
            StatusCode::BAD_REQUEST,
            &json!({ "ok": false, "error": "URL tidak valid" }),
        )
    };
    let Some(Value::Object(o)) = parse_json(&body) else {
        return Ok(invalid());
    };
    let target = o
        .get("targetUrl")
        .and_then(Value::as_str)
        .filter(|u| is_http_url(u));
    let secret = o
        .get("secretKey")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty());
    let (Some(target), Some(secret)) = (target, secret) else {
        return Ok(invalid());
    };

    let payload = serde_json::to_string(&TestPayload {
        event: "order.paid.test",
        timestamp: now_iso(),
        data: TestData {
            order_number: "LNG-TEST-0001",
            buyer_name: "Test Buyer",
            buyer_email: "test@example.com",
            total_amount: 99000,
        },
    })?;
    let signature = webhooks_out::sign_payload(&payload, secret);
    let res = state
        .http
        .post(target)
        .timeout(Duration::from_secs(7))
        .header(header::CONTENT_TYPE, "application/json")
        .header("X-Ling-Event", "order.paid.test")
        .header("X-Ling-Signature", signature)
        .body(payload)
        .send()
        .await;
    Ok(match res {
        Ok(r) => {
            private_json(&json!({ "ok": r.status().is_success(), "status": r.status().as_u16() }))
        }
        Err(e) => private_json(&json!({ "ok": false, "error": e.to_string() })),
    })
}

// ---------------------------------------------------------------------------------------------
// Ebooks (Google Drive link mode)
// ---------------------------------------------------------------------------------------------

struct EbookInput {
    id: Option<String>,
    title: String,
    author: Option<String>,
    description: Option<String>,
    status: String,
    product_ids: Vec<String>,
    page_count: Opt<f64>,
    cover_url: Opt<String>,
    drive_url: Option<String>,
}

fn parse_ebook(o: &Obj, update: bool) -> VResult<EbookInput> {
    let id = if update {
        let id = req(string(o, "id", 0, usize::MAX, false)?, "id")?;
        if !is_uuid(&id) {
            return Err(bad("id"));
        }
        Some(id)
    } else {
        None
    };
    let empty_to_none = |v: Opt<String>| v.into_option().filter(|s| !s.is_empty());
    let drive_url = string(o, "drive_url", 5, 1000, true)?;
    let drive_url = if update {
        not_null(drive_url, "drive_url")?
    } else {
        Some(req(drive_url, "drive_url")?)
    };
    let page_count = number(o, "page_count", true, |n| n > 0.0 && n <= 100000.0)?;
    Ok(EbookInput {
        id,
        title: req(string(o, "title", 2, 200, true)?, "title")?,
        author: empty_to_none(string(o, "author", 0, 160, true)?),
        description: empty_to_none(string(o, "description", 0, 4000, true)?),
        status: not_null(one_of(o, "status", &["draft", "published"])?, "status")?
            .unwrap_or_else(|| "published".into()),
        product_ids: not_null(uuid_list(o, "product_ids", 50)?, "product_ids")?.unwrap_or_default(),
        page_count,
        cover_url: string(o, "cover_url", 0, 600, true)?,
        drive_url,
    })
}

/// Object path inside the public cover bucket for one of our own Supabase public URLs.
fn supabase_cover_path(state: &SharedState, value: Option<&str>) -> Option<String> {
    let value = value.filter(|v| v.starts_with("http"))?;
    let base = state.cfg.supabase_url.as_deref()?;
    if !value.starts_with(base) {
        return None;
    }
    let marker = format!("/storage/v1/object/public/{COVER_BUCKET}/");
    let idx = value.find(&marker)?;
    let path = value[idx + marker.len()..]
        .split('?')
        .next()
        .unwrap_or_default();
    (!path.is_empty()).then(|| path.to_string())
}

async fn cleanup_supabase_cover(state: &SharedState, cover: Option<&str>) {
    let (Some(path), Some(db)) = (supabase_cover_path(state, cover), state.supa.as_ref()) else {
        return;
    };
    if let Err(e) = db.storage_remove(COVER_BUCKET, &[path]).await {
        eprintln!("[admin-ebooks] cover cleanup: {}", e.message);
    }
}

async fn replace_product_links(
    db: &Supabase,
    ebook_id: &str,
    product_ids: &[String],
) -> Result<(), PgError> {
    if let Err(e) = svc(db, "product_ebooks")
        .eq("ebook_id", ebook_id)
        .delete()
        .await
    {
        eprintln!("[admin-ebooks] unlink products: {}", e.message);
    }
    if !product_ids.is_empty() {
        let rows: Vec<Value> = product_ids
            .iter()
            .enumerate()
            .map(|(i, pid)| json!({ "product_id": pid, "ebook_id": ebook_id, "sort_order": i }))
            .collect();
        svc(db, "product_ebooks").insert(Value::Array(rows)).await?;
    }
    Ok(())
}

fn internal(fallback: &str) -> impl Fn(PgError) -> ApiError + '_ {
    move |e| {
        eprintln!("[admin-ebooks] {}", e.message);
        ApiError::internal(fallback)
    }
}

async fn ebook_row(db: &Supabase, id: &str) -> Value {
    svc(db, "ebooks")
        .select(ADMIN_EBOOK_COLS)
        .eq("id", id)
        .maybe_single()
        .fetch()
        .await
        .unwrap_or(Value::Null)
}

fn validate_cover(state: &SharedState, cover: &Opt<String>) -> ApiResult<()> {
    if let Opt::Val(c) = cover
        && !c.is_empty()
        && supabase_cover_path(state, Some(c)).is_none()
    {
        return Err(ApiError::bad_request("URL cover tidak valid."));
    }
    Ok(())
}

/// Registers an ebook backed by a Google Drive PDF link. `{ ebook }` (201).
async fn create_ebook(
    State(state): State<SharedState>,
    _admin: AdminUser,
    body: Bytes,
) -> ApiResult<Response> {
    let db = state.db()?;
    let o = body_object(&body, "Data ebook tidak valid.")?;
    let input =
        parse_ebook(&o, false).map_err(|_| ApiError::bad_request("Data ebook tidak valid."))?;
    validate_cover(&state, &input.cover_url)?;

    let file = drive::probe_drive_pdf(input.drive_url.as_deref().unwrap_or_default()).await?;
    let cover = input
        .cover_url
        .clone()
        .into_option()
        .filter(|c| !c.is_empty())
        .unwrap_or_else(|| format!("{DRIVE_THUMB_PREFIX}{}", file.file_id));
    let mut row = Obj::new();
    row.insert("title".into(), input.title.into());
    row.insert("author".into(), input.author.into());
    row.insert("description".into(), input.description.into());
    row.insert("status".into(), input.status.into());
    row.insert("drive_file_id".into(), file.file_id.clone().into());
    row.insert("cover_drive_file_id".into(), cover.into());
    row.insert("mime_type".into(), file.mime_type.into());
    row.insert("file_size_bytes".into(), file.file_size_bytes.into());
    row.insert(
        "page_count".into(),
        input.page_count.into_option().map_or(Value::Null, f64_json),
    );

    let inserted = match svc(db, "ebooks")
        .select("id")
        .insert(Value::Object(row))
        .await
    {
        Ok(v) => first_row(v),
        Err(e) if e.is("23505") => {
            return Err(ApiError::conflict(
                "File PDF Google Drive ini sudah terdaftar di daftar ebook Anda.",
            ));
        }
        Err(e) => return Err(internal("Gagal menyimpan ebook.")(e)),
    };
    let id = inserted
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| ApiError::internal("Gagal menyimpan ebook."))?
        .to_string();
    replace_product_links(db, &id, &input.product_ids)
        .await
        .map_err(internal("Gagal menyimpan ebook."))?;
    Ok(created(&json!({ "ebook": ebook_row(db, &id).await })))
}

async fn update_ebook(
    State(state): State<SharedState>,
    _admin: AdminUser,
    body: Bytes,
) -> ApiResult<Response> {
    let db = state.db()?;
    let o = body_object(&body, "Data ebook tidak valid.")?;
    let input =
        parse_ebook(&o, true).map_err(|_| ApiError::bad_request("Data ebook tidak valid."))?;
    validate_cover(&state, &input.cover_url)?;
    let id = input.id.clone().unwrap_or_default();
    let fail = internal("Gagal memperbarui ebook.");

    let current = svc(db, "ebooks")
        .select("drive_file_id, cover_drive_file_id")
        .eq("id", &id)
        .maybe_single()
        .fetch()
        .await
        .map_err(&fail)?;
    if current.is_null() {
        return Err(ApiError::not_found("Ebook tidak ditemukan."));
    }
    let current_drive = current
        .get("drive_file_id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let current_cover = current
        .get("cover_drive_file_id")
        .and_then(Value::as_str)
        .map(str::to_string);

    let mut next_drive = current_drive.clone();
    let mut size_update: Option<Option<u64>> = None;
    if let Some(drive_url) = &input.drive_url {
        let candidate = drive::parse_drive_file_id(drive_url)?;
        if candidate != current_drive {
            let probed = drive::probe_drive_pdf(drive_url).await?;
            next_drive = probed.file_id;
            size_update = Some(probed.file_size_bytes);
        }
    }

    let mut next_cover = current_cover.clone();
    let mut cover_changed = false;
    if !input.cover_url.is_absent() {
        let resolved = input
            .cover_url
            .clone()
            .into_option()
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| format!("{DRIVE_THUMB_PREFIX}{next_drive}"));
        if Some(&resolved) != current_cover.as_ref() {
            next_cover = Some(resolved);
            cover_changed = true;
        }
    } else if next_drive != current_drive
        && current_cover
            .as_deref()
            .is_none_or(|c| c.is_empty() || c.starts_with(DRIVE_THUMB_PREFIX))
    {
        next_cover = Some(format!("{DRIVE_THUMB_PREFIX}{next_drive}"));
        cover_changed = true;
    }

    let mut update = Obj::new();
    update.insert("title".into(), input.title.into());
    update.insert("author".into(), input.author.into());
    update.insert("description".into(), input.description.into());
    update.insert("status".into(), input.status.into());
    update.insert("drive_file_id".into(), next_drive.into());
    if let Some(size) = size_update {
        update.insert("file_size_bytes".into(), size.into());
    }
    match input.page_count {
        Opt::Absent => {}
        Opt::Null => {
            update.insert("page_count".into(), Value::Null);
        }
        Opt::Val(n) => {
            update.insert("page_count".into(), f64_json(n));
        }
    }
    if cover_changed {
        update.insert("cover_drive_file_id".into(), next_cover.into());
    }
    update.insert("updated_at".into(), now_iso().into());

    match svc(db, "ebooks")
        .eq("id", &id)
        .update(Value::Object(update))
        .await
    {
        Ok(_) => {}
        Err(e) if e.is("23505") => {
            return Err(ApiError::conflict(
                "Link PDF Google Drive tersebut sudah dipakai oleh ebook lain.",
            ));
        }
        Err(e) => return Err(fail(e)),
    }
    replace_product_links(db, &id, &input.product_ids)
        .await
        .map_err(&fail)?;
    forget_ebook_files(&state, &id);
    if cover_changed && current_cover.is_some() {
        cleanup_supabase_cover(&state, current_cover.as_deref()).await;
    }
    Ok(private_json(&json!({ "ebook": ebook_row(db, &id).await })))
}

async fn remove_ebook(
    State(state): State<SharedState>,
    _admin: AdminUser,
    Query(q): Query<HashMap<String, String>>,
) -> ApiResult<Response> {
    let db = state.db()?;
    let id = query_param(&q, "id")
        .filter(|s| is_uuid(s))
        .ok_or_else(|| ApiError::bad_request("Id ebook tidak valid."))?;
    let ebook = svc(db, "ebooks")
        .select("cover_drive_file_id")
        .eq("id", id)
        .maybe_single()
        .fetch()
        .await
        .unwrap_or(Value::Null);
    if ebook.is_null() {
        return Ok(ok());
    }
    svc(db, "ebooks").eq("id", id).delete().await?;
    forget_ebook_files(&state, id);
    cleanup_supabase_cover(
        &state,
        ebook.get("cover_drive_file_id").and_then(Value::as_str),
    )
    .await;
    Ok(ok())
}

struct GrantInput {
    emails: Vec<String>,
    all: bool,
    ebook_ids: Vec<String>,
    expires_at: Option<String>,
    note: Option<String>,
}

fn parse_grants(o: &Obj) -> VResult<GrantInput> {
    let emails = match o.get("emails") {
        Some(Value::Array(a)) if !a.is_empty() && a.len() <= 200 => a
            .iter()
            .map(|v| {
                let e = v
                    .as_str()
                    .map(|s| s.trim().to_lowercase())
                    .ok_or_else(|| "Email tidak valid.".to_string())?;
                if is_email(&e) {
                    Ok(e)
                } else {
                    Err(format!("Email tidak valid: {e}"))
                }
            })
            .collect::<VResult<Vec<_>>>()?,
        _ => return Err("Masukkan 1-200 email.".into()),
    };
    let all = not_null(boolean(o, "all")?, "all")?.unwrap_or(false);
    let ebook_ids = not_null(uuid_list(o, "ebook_ids", 500)?, "ebook_ids")?.unwrap_or_default();
    let expires_at = string(o, "expires_at", 0, usize::MAX, false)?.into_option();
    if expires_at
        .as_deref()
        .is_some_and(|d| chrono::DateTime::parse_from_rfc3339(d).is_err())
    {
        return Err("Tanggal kedaluwarsa tidak valid.".into());
    }
    let note = string(o, "note", 0, 300, true)?
        .into_option()
        .filter(|n| !n.is_empty());
    if !all && ebook_ids.is_empty() {
        return Err("Pilih minimal satu ebook.".into());
    }
    let dedupe = |v: Vec<String>| {
        let mut seen = HashSet::new();
        v.into_iter()
            .filter(|x| seen.insert(x.clone()))
            .collect::<Vec<_>>()
    };
    Ok(GrantInput {
        emails: dedupe(emails),
        all,
        ebook_ids: dedupe(ebook_ids),
        expires_at,
        note,
    })
}

/// Free reading access for emails: selected ebooks or all. `{ grants, linkedAccounts, totalEmails }` (201).
async fn create_grants(
    State(state): State<SharedState>,
    AdminUser(admin): AdminUser,
    body: Bytes,
) -> ApiResult<Response> {
    let db = state.db()?;
    let o = body_object(&body, "Data akses tidak valid.")?;
    let input = parse_grants(&o).map_err(bad_req)?;

    // Link to existing accounts right away (other emails match once they register).
    let profiles = svc(db, "profiles")
        .select("id, email")
        .in_list("email", &input.emails)
        .rows()
        .await
        .unwrap_or_default();
    let user_by_email: HashMap<String, String> = profiles
        .iter()
        .filter_map(|p| {
            Some((
                p.get("email")?.as_str()?.to_lowercase(),
                p.get("id")?.as_str()?.to_string(),
            ))
        })
        .collect();

    // Partial unique indexes can't be targeted by an upsert, so replace overlapping rows.
    let mut del = svc(db, "ebook_grants").in_list("email", &input.emails);
    if !input.all {
        del = del.in_list("ebook_id", &input.ebook_ids);
    }
    del.delete().await?;

    let targets: Vec<Option<&String>> = if input.all {
        vec![None]
    } else {
        input.ebook_ids.iter().map(Some).collect()
    };
    let (note, expires_at, granted_by, users) =
        (&input.note, &input.expires_at, &admin.id, &user_by_email);
    let rows: Vec<Value> = input
        .emails
        .iter()
        .flat_map(|email| {
            targets.iter().map(move |ebook_id| {
                json!({
                    "email": email,
                    "ebook_id": ebook_id,
                    "user_id": users.get(email),
                    "note": note,
                    "expires_at": expires_at,
                    "granted_by": granted_by,
                })
            })
        })
        .collect();
    let grants = svc(db, "ebook_grants")
        .select(GRANT_COLS)
        .insert(Value::Array(rows))
        .await?;
    Ok(created(
        &json!({ "grants": grants, "linkedAccounts": user_by_email.len(), "totalEmails": input.emails.len() }),
    ))
}

/// Revokes one grant (`?id=`) or every grant of an email (`?email=`).
async fn remove_grants(
    State(state): State<SharedState>,
    _admin: AdminUser,
    Query(q): Query<HashMap<String, String>>,
) -> ApiResult<Response> {
    let db = state.db()?;
    let id = query_param(&q, "id").filter(|s| is_uuid(s));
    let email = q
        .get("email")
        .map(|e| e.trim().to_lowercase())
        .filter(|e| is_email(e));
    let query = match (id, email) {
        (Some(id), _) => svc(db, "ebook_grants").eq("id", id),
        (None, Some(email)) => svc(db, "ebook_grants").eq("email", email),
        _ => return Err(ApiError::bad_request("Parameter tidak valid.")),
    };
    query.delete().await?;
    Ok(ok())
}

/// Admin preview of Drive's auto-generated PDF thumbnail (`?thumb=<fileId>`), streamed.
async fn drive_thumb_preview(
    _admin: AdminUser,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let file_id = q
        .get("thumb")
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    if file_id.is_empty() {
        return StatusCode::BAD_REQUEST.into_response();
    }
    match drive::fetch_drive_thumbnail(&file_id).await {
        Ok(upstream) => {
            let ct = upstream
                .headers()
                .get(header::CONTENT_TYPE)
                .cloned()
                .unwrap_or(HeaderValue::from_static("image/jpeg"));
            let mut res = Response::new(drive::body_of(upstream));
            let h = res.headers_mut();
            h.insert(header::CONTENT_TYPE, ct);
            h.insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("private, max-age=300"),
            );
            h.insert(
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            );
            res
        }
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

/// Validates a Drive share link (public access + `%PDF-`).
/// `{ fileId, fileName, fileSizeBytes, thumbPreviewUrl }`.
async fn inspect_drive_link(
    State(state): State<SharedState>,
    _admin: AdminUser,
    body: Bytes,
) -> ApiResult<Response> {
    state.db()?;
    let invalid = || ApiError::bad_request("Masukkan link Google Drive yang valid.");
    let o = body_object(&body, "Masukkan link Google Drive yang valid.")?;
    let url = string(&o, "drive_url", 5, 1000, true)
        .ok()
        .and_then(Opt::into_option)
        .ok_or_else(invalid)?;
    let info = drive::probe_drive_pdf(&url).await?;
    Ok(private_json(&json!({
        "fileId": info.file_id,
        "fileName": info.file_name,
        "fileSizeBytes": info.file_size_bytes,
        "thumbPreviewUrl": format!("/api/admin/ebooks/upload?thumb={}", urlencoding::encode(&info.file_id)),
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_router_builds_without_overlapping_routes() {
        let _ = crate::app();
    }

    #[test]
    fn detects_cover_images_by_magic_bytes() {
        let mut jpg = vec![0xff, 0xd8, 0xff, 0xe0];
        jpg.resize(16, 0);
        assert_eq!(detect_image_type(&jpg), Some(("jpg", "image/jpeg")));
        let mut png = vec![0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
        png.resize(16, 0);
        assert_eq!(detect_image_type(&png), Some(("png", "image/png")));
        assert_eq!(
            detect_image_type(b"RIFF\0\0\0\0WEBPVP8 "),
            Some(("webp", "image/webp"))
        );
        assert_eq!(
            detect_image_type(b"\0\0\0\x1cftypavif\0\0"),
            Some(("avif", "image/avif"))
        );
        assert_eq!(detect_image_type(b"GIF89a-------"), None);
        assert_eq!(detect_image_type(b"short"), None);
    }

    #[test]
    fn extracts_the_file_part_from_multipart() {
        let body = b"--XyZ\r\nContent-Disposition: form-data; name=\"note\"\r\n\r\nhello\r\n--XyZ\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.png\"\r\nContent-Type: image/png\r\n\r\n\x89PNG\r\n\x1a\nDATA\r\n--XyZ--\r\n";
        let ct = "multipart/form-data; boundary=XyZ";
        assert_eq!(
            multipart_file(ct, body, "file"),
            Some(&b"\x89PNG\r\n\x1a\nDATA"[..])
        );
        assert_eq!(
            multipart_file(ct, body, "note"),
            None,
            "text fields are not files"
        );
        assert_eq!(multipart_file("application/json", body, "file"), None);
        assert_eq!(
            multipart_file("multipart/form-data; boundary=\"XyZ\"", body, "missing"),
            None
        );
    }

    #[test]
    fn validates_like_zod() {
        assert!(is_uuid("6f1c2a9e-1b2c-4d5e-8f90-123456789abc"));
        assert!(!is_uuid("6f1c2a9e1b2c4d5e8f90123456789abc"));
        assert!(is_email("a.b+c@example.co.id"));
        assert!(!is_email("a..b@example.com"));
        assert!(!is_email("@example.com"));
        assert!(is_http_url("https://hooks.example.com/x"));
        assert!(!is_http_url("file:///etc/passwd"));
        assert!(!is_http_url("gopher://x"));
    }

    #[test]
    fn parses_products_with_defaults_and_presence() {
        let o = json!({ "type": "digital", "title": "Ebook", "slug": "Ebook Keuangan!", "price": 99000, "description": null })
            .as_object()
            .cloned()
            .unwrap();
        let p = parse_product(&o).unwrap();
        assert_eq!(p.fields["slug"], "ebook-keuangan");
        assert_eq!(p.fields["status"], "published");
        assert_eq!(p.fields["affiliate_commission_pct"], 20);
        assert_eq!(p.fields["price"], 99000);
        assert_eq!(p.fields["description"], Value::Null);
        assert!(!p.fields.contains_key("short_description"));
        let bad = json!({ "type": "digital", "title": "Ebook", "slug": "e", "price": 1 })
            .as_object()
            .cloned()
            .unwrap();
        assert!(parse_product(&bad).is_err());
    }

    #[test]
    fn grants_require_an_ebook_unless_all() {
        let o = json!({ "emails": [" A@B.com ", "a@b.com"] })
            .as_object()
            .cloned()
            .unwrap();
        assert_eq!(
            parse_grants(&o).err().as_deref(),
            Some("Pilih minimal satu ebook.")
        );
        let o = json!({ "emails": [" A@B.com ", "a@b.com"], "all": true })
            .as_object()
            .cloned()
            .unwrap();
        assert_eq!(parse_grants(&o).unwrap().emails, vec!["a@b.com"]);
    }

    #[test]
    fn buckets_revenue_by_wib_day() {
        let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        let rows = vec![
            json!({ "total_amount": 1000, "paid_at": "2026-11-30T18:00:00+00:00" }), // 01:00 WIB Dec 1
            json!({ "total_amount": "500", "paid_at": null, "created_at": "2026-11-29T10:00:00+00:00" }),
        ];
        let days = last_7_days(&rows, today);
        assert_eq!(days.len(), 7);
        assert_eq!(days[6]["key"], "2026-12-01");
        assert_eq!(days[6]["label"], "Sel");
        assert_eq!(days[6]["revenue"], 1000);
        assert_eq!(days[4]["revenue"], 500);
    }
}
