//! Payment status sync + auto-fulfillment (port of `src/lib/order-fulfillment.ts`) and the
//! one-time "access ready" email (port of `src/lib/order-access-email.ts`).

use serde_json::{Value, json};

use crate::checkout_engine::calculate_affiliate_commission;
use crate::email::{EmailMessage, escape_html, send_email};
use crate::midtrans::map_status;
use crate::order_token::build_access_url;
use crate::state::SharedState;
use crate::supabase::Key;
use crate::utils::{format_idr, generate_ticket_code, now_iso, num, num_json};
use crate::webhooks_out;

pub struct SyncParams<'a> {
    pub midtrans_order_id: &'a str,
    pub transaction_status: &'a str,
    pub fraud_status: Option<&'a str>,
    pub payment_type: Option<&'a str>,
    pub raw_payload: Option<Value>,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct SyncResult {
    pub simulated: bool,
    pub found: bool,
    pub idempotent: bool,
    pub status: Option<String>,
}

impl SyncResult {
    fn found(status: &str) -> Self {
        Self { found: true, status: Some(status.to_string()), ..Default::default() }
    }
    fn idempotent(status: &str) -> Self {
        Self { found: true, idempotent: true, status: Some(status.to_string()), ..Default::default() }
    }
}

const ORDER_COLUMNS: &str = "id, order_number, buyer_user_id, buyer_name, buyer_email, buyer_phone, voucher_id, affiliate_id, subtotal, discount_amount, total_amount, payment_status, payment_method, buyer_note";

/// Applies a Midtrans status to an order. Idempotent: the status transition is a
/// compare-and-set on the status we read, so when the webhook and a status poll race only one
/// of them runs fulfillment. Everything is awaited (payment-critical).
pub async fn sync_order_payment_status(state: &SharedState, p: SyncParams<'_>) -> SyncResult {
    let Some(db) = state.supa.as_ref().filter(|d| d.has_service_key()) else {
        return SyncResult { simulated: true, ..Default::default() };
    };

    let order = match db
        .from("orders", Key::Service)
        .select(ORDER_COLUMNS)
        .eq("midtrans_order_id", p.midtrans_order_id)
        .maybe_single()
        .fetch()
        .await
    {
        Ok(o) if o.is_object() => o,
        _ => return SyncResult::default(),
    };
    let order_id = order["id"].as_str().unwrap_or_default().to_string();
    let current = order["payment_status"].as_str().unwrap_or("pending").to_string();
    let next = map_status(p.transaction_status, p.fraud_status);
    let raw = p.raw_payload.clone().unwrap_or(Value::Null);

    // Paid orders only move to refunded; fulfillment never re-runs
    if current == "paid" {
        if next == "refunded" {
            let _ = db
                .from("orders", Key::Service)
                .eq("id", &order_id)
                .update(json!({ "payment_status": "refunded", "midtrans_raw_payload": raw, "updated_at": now_iso() }))
                .await;
            return SyncResult::found("refunded");
        }
        return SyncResult::idempotent("paid");
    }
    if current == next {
        return SyncResult::idempotent(next);
    }

    let now = now_iso();
    // Keep the specific method chosen at checkout (e.g. "bca_va") over Midtrans' generic type
    let method = order["payment_method"].as_str().or(p.payment_type).map(str::to_string);
    let transitioned = db
        .from("orders", Key::Service)
        .eq("id", &order_id)
        .eq("payment_status", &current)
        .select("id")
        .update(json!({
            "payment_status": next,
            "payment_method": method,
            "midtrans_raw_payload": raw,
            "paid_at": if next == "paid" { Value::from(now.clone()) } else { Value::Null },
            "updated_at": now,
        }))
        .await
        .unwrap_or_default();
    if transitioned.is_empty() {
        return SyncResult::idempotent(next);
    }

    if next == "expired" || next == "cancelled" {
        let _ = db
            .from("appointment_bookings", Key::Service)
            .eq("order_id", &order_id)
            .update(json!({ "status": "cancelled" }))
            .await;
        webhooks_out::dispatch(
            state,
            "order.expired",
            json!({ "order_number": order["order_number"], "buyer_email": order["buyer_email"], "status": next }),
        )
        .await;
        return SyncResult::found(next);
    }

    if next == "paid" {
        fulfill_paid_order(state, &order, method.as_deref()).await;
    }
    SyncResult::found(next)
}

async fn fulfill_paid_order(state: &SharedState, order: &Value, method: Option<&str>) {
    let Some(db) = state.supa.as_ref() else { return };
    let order_id = order["id"].as_str().unwrap_or_default();

    // Items with their product (one round-trip) while the voucher usage is bumped
    let items_q = db
        .from("order_items", Key::Service)
        .select("id, product_id, variant_id, product_title, product_type, total_price, quantity, metadata, products(id, affiliate_enabled, affiliate_commission_pct, metadata)")
        .eq("order_id", order_id)
        .rows();
    let voucher_bump = async {
        let Some(vid) = order["voucher_id"].as_str() else { return };
        let Ok(v) = db.from("vouchers", Key::Service).select("used_count").eq("id", vid).maybe_single().fetch().await else { return };
        if v.is_object() {
            let _ = db
                .from("vouchers", Key::Service)
                .eq("id", vid)
                .update(json!({ "used_count": num(&v["used_count"]) as i64 + 1 }))
                .await;
        }
    };
    let (items, ()) = tokio::join!(items_q, voucher_bump);
    let items = items.unwrap_or_default();

    let affiliate_id = order["affiliate_id"].as_str().filter(|s| !s.is_empty());
    let order_subtotal = num(&order["subtotal"]);
    let order_discount = num(&order["discount_amount"]);

    for item in &items {
        let product = match &item["products"] {
            Value::Array(a) => a.first().cloned().unwrap_or(Value::Null),
            other => other.clone(),
        };
        let product_id = &item["product_id"];
        match item["product_type"].as_str().unwrap_or("") {
            "course" => {
                let _ = db
                    .from("course_enrollments", Key::Service)
                    .upsert(
                        json!({ "order_id": order_id, "product_id": product_id, "user_id": order["buyer_user_id"], "buyer_email": order["buyer_email"] }),
                        "product_id,buyer_email",
                        false,
                    )
                    .await;
            }
            "appointment" => {
                let _ = db
                    .from("appointment_bookings", Key::Service)
                    .eq("order_id", order_id)
                    .update(json!({ "status": "confirmed" }))
                    .await;
            }
            "event" => {
                let _ = db
                    .from("event_tickets", Key::Service)
                    .insert(json!({
                        "order_id": order_id,
                        "product_id": product_id,
                        "buyer_user_id": order["buyer_user_id"],
                        "ticket_code": generate_ticket_code(),
                        "attendee_name": order["buyer_name"],
                        "attendee_email": order["buyer_email"],
                        "attendee_phone": order["buyer_phone"],
                        "status": "valid",
                    }))
                    .await;
            }
            "membership" => {
                let days = product["metadata"]["duration_days"].as_f64().unwrap_or(30.0);
                let expires = (chrono::Utc::now() + chrono::Duration::milliseconds((days * 86_400_000.0) as i64))
                    .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
                let _ = db
                    .from("membership_subscriptions", Key::Service)
                    .insert(json!({
                        "order_id": order_id,
                        "product_id": product_id,
                        "user_id": order["buyer_user_id"],
                        "buyer_email": order["buyer_email"],
                        "status": "active",
                        "starts_at": now_iso(),
                        "expires_at": expires,
                    }))
                    .await;
            }
            "donation" => {
                let meta = &item["metadata"];
                let anonymous = meta["donation_anonymous"].as_bool().unwrap_or(false);
                let message = meta["buyer_note"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .or_else(|| order["buyer_note"].as_str().filter(|s| !s.is_empty()));
                let _ = db
                    .from("donations", Key::Service)
                    .upsert(
                        json!({
                            "order_id": order_id,
                            "product_id": product_id,
                            "supporter_name": if anonymous { Value::from("Anonim") } else { order["buyer_name"].clone() },
                            "is_anonymous": anonymous,
                            "message": message,
                            "amount": num_json(num(&item["total_price"])),
                            "is_visible": true,
                        }),
                        "order_id",
                        false,
                    )
                    .await;
            }
            _ => {}
        }

        // Affiliate commission ledger
        let (Some(aff_id), true) = (affiliate_id, product["affiliate_enabled"].as_bool().unwrap_or(false)) else { continue };
        let pct = num(&product["affiliate_commission_pct"]);
        let total_price = num(&item["total_price"]);
        let proportional_net = (total_price
            - if order_subtotal > 0.0 { (total_price / order_subtotal) * order_discount } else { 0.0 })
        .max(0.0);
        let commission = calculate_affiliate_commission(proportional_net, pct);
        if commission <= 0.0 {
            continue;
        }
        let _ = db
            .from("affiliate_commissions", Key::Service)
            .upsert(
                json!({
                    "affiliate_id": aff_id,
                    "order_id": order_id,
                    "product_id": product_id,
                    "order_net_amount": proportional_net.round() as i64,
                    "commission_pct": num_json(pct),
                    "commission_amount": num_json(commission),
                    "status": "available",
                }),
                "affiliate_id,order_id,product_id",
                false,
            )
            .await;
        if let Ok(aff) = db.from("affiliates", Key::Service).select("total_conversions, total_earned").eq("id", aff_id).maybe_single().fetch().await
            && aff.is_object()
        {
            let _ = db
                .from("affiliates", Key::Service)
                .eq("id", aff_id)
                .update(json!({
                    "total_conversions": num(&aff["total_conversions"]) as i64 + 1,
                    "total_earned": num_json(num(&aff["total_earned"]) + commission),
                }))
                .await;
        }
    }

    // Analytics, outbound webhooks and the buyer email are independent: run them together
    let first_product = items.first().map(|i| i["product_id"].clone()).unwrap_or(Value::Null);
    let analytics = async {
        let _ = db
            .from("analytics_events", Key::Service)
            .insert(json!({ "event_type": "purchase", "product_id": first_product, "revenue_amount": num_json(num(&order["total_amount"])) }))
            .await;
    };
    let hook = webhooks_out::dispatch(
        state,
        "order.paid",
        json!({
            "order_number": order["order_number"],
            "buyer_name": order["buyer_name"],
            "buyer_email": order["buyer_email"],
            "buyer_phone": order["buyer_phone"],
            "total_amount": num_json(num(&order["total_amount"])),
            "payment_method": method,
            "items": items.iter().map(|i| json!({
                "title": i["product_title"],
                "type": i["product_type"],
                "price": num_json(num(&i["total_price"])),
            })).collect::<Vec<_>>(),
        }),
    );
    let email = send_order_access_email(state, order_id);
    tokio::join!(analytics, hook, email);
}

/// Sends the "payment received + access link" email exactly once per order: the row is
/// claimed first (`access_email_sent_at`), and a failed send releases the claim for a retry.
pub async fn send_order_access_email(state: &SharedState, order_id: &str) {
    let Some(db) = state.supa.as_ref() else { return };
    let claimed_at = now_iso();
    let claimed = db
        .from("orders", Key::Service)
        .eq("id", order_id)
        .eq("payment_status", "paid")
        .is_null("access_email_sent_at")
        .select("order_number, buyer_name, buyer_email, total_amount, payment_method")
        .update(json!({ "access_email_sent_at": claimed_at }))
        .await;
    let Some(claimed) = claimed.ok().and_then(|rows| rows.into_iter().next()) else { return };

    let (items, settings) = tokio::join!(
        db.from("order_items", Key::Service)
            .select("product_title, product_type, total_price, quantity")
            .eq("order_id", order_id)
            .limit(20)
            .rows(),
        db.from("store_settings", Key::Service).select("brand_name").eq("singleton_key", "primary").maybe_single().fetch(),
    );
    let brand = settings
        .ok()
        .and_then(|s| s["brand_name"].as_str().filter(|b| !b.is_empty()).map(str::to_string))
        .unwrap_or_else(|| "Ling".into());
    let order_number = claimed["order_number"].as_str().unwrap_or_default();
    let access_url =
        build_access_url(&state.cfg.app_url, order_number).unwrap_or_else(|| format!("{}/member", state.cfg.app_url));
    let items: Vec<EmailItem> = items
        .unwrap_or_default()
        .iter()
        .map(|i| EmailItem {
            product_title: i["product_title"].as_str().unwrap_or_default().to_string(),
            product_type: i["product_type"].as_str().unwrap_or_default().to_string(),
            total_price: num(&i["total_price"]),
        })
        .collect();
    let rendered = render_access_email(&AccessEmailInput {
        brand: &brand,
        order_number,
        buyer_name: claimed["buyer_name"].as_str().unwrap_or_default(),
        total_amount: num(&claimed["total_amount"]),
        access_url: &access_url,
        items: &items,
    });
    let to = claimed["buyer_email"].as_str().unwrap_or_default();
    let outcome = send_email(
        &state.http,
        &EmailMessage { to, subject: &rendered.subject, html: &rendered.html, text: &rendered.text, reply_to: None },
    )
    .await;
    if !outcome.ok {
        let _ = db
            .from("orders", Key::Service)
            .eq("id", order_id)
            .eq("access_email_sent_at", &claimed_at)
            .update(json!({ "access_email_sent_at": null }))
            .await;
    }
}

pub struct EmailItem {
    pub product_title: String,
    pub product_type: String,
    pub total_price: f64,
}

pub struct AccessEmailInput<'a> {
    pub brand: &'a str,
    pub order_number: &'a str,
    pub buyer_name: &'a str,
    pub total_amount: f64,
    pub access_url: &'a str,
    pub items: &'a [EmailItem],
}

pub struct RenderedEmail {
    pub subject: String,
    pub html: String,
    pub text: String,
}

fn type_hint(t: &str) -> &'static str {
    match t {
        "digital" => "File / link unduhan siap diakses",
        "course" => "Kelas online siap dipelajari",
        "appointment" => "Jadwal sesi 1-on-1 terkonfirmasi",
        "event" => "E-tiket kamu sudah terbit",
        "membership" => "Membership aktif",
        "physical" => "Pesanan sedang dikemas",
        "donation" => "Terima kasih atas dukunganmu",
        _ => "Siap diakses",
    }
}

/// Pure template (no I/O), same markup as the Next app.
pub fn render_access_email(input: &AccessEmailInput) -> RenderedEmail {
    let first_name = input.buyer_name.split(' ').next().filter(|s| !s.is_empty()).unwrap_or("Kak");
    let e = escape_html;
    let item_rows: String = input
        .items
        .iter()
        .map(|i| {
            format!(
                r#"
        <tr>
          <td style="padding:10px 0;border-bottom:1px solid #e2e8f0;">
            <div style="font-weight:800;color:#0f172a;font-size:14px;">{}</div>
            <div style="color:#475569;font-size:12px;margin-top:2px;">{}</div>
          </td>
          <td style="padding:10px 0;border-bottom:1px solid #e2e8f0;text-align:right;font-weight:800;color:#0f172a;font-size:14px;white-space:nowrap;">
            {}
          </td>
        </tr>"#,
                e(&i.product_title),
                e(type_hint(&i.product_type)),
                e(&format_idr(i.total_price))
            )
        })
        .collect();

    let html = format!(
        r#"<!doctype html>
<html lang="id"><body style="margin:0;background:#f4f8fb;font-family:Arial,Helvetica,sans-serif;">
  <table role="presentation" width="100%" cellpadding="0" cellspacing="0" style="background:#f4f8fb;padding:24px 12px;">
    <tr><td align="center">
      <table role="presentation" width="100%" cellpadding="0" cellspacing="0" style="max-width:520px;background:#ffffff;border:2px solid #0f172a;border-radius:16px;">
        <tr><td style="padding:28px 28px 8px;">
          <div style="font-size:13px;font-weight:800;color:#0e7490;letter-spacing:.04em;text-transform:uppercase;">{brand}</div>
          <h1 style="margin:10px 0 6px;font-size:22px;color:#0f172a;">Pembayaran berhasil, {first}!</h1>
          <p style="margin:0;color:#334155;font-size:14px;line-height:1.6;">
            Terima kasih. Pembayaran untuk pesanan <b style="font-family:monospace;">{order}</b> sudah kami terima. Akses produkmu ada di tombol di bawah.
          </p>
        </td></tr>
        <tr><td style="padding:20px 28px 4px;" align="center">
          <a href="{url}" style="display:inline-block;background:#22d3ee;color:#0f172a;text-decoration:none;font-weight:800;font-size:15px;padding:14px 28px;border:2px solid #0f172a;border-radius:12px;">
            Buka Akses Produk
          </a>
          <div style="margin-top:10px;font-size:11px;color:#64748b;">Simpan email ini. Link ini khusus untukmu, jangan dibagikan.</div>
        </td></tr>
        <tr><td style="padding:20px 28px 8px;">
          <table role="presentation" width="100%" cellpadding="0" cellspacing="0">
            {rows}
            <tr>
              <td style="padding:12px 0 0;font-weight:800;color:#0f172a;font-size:14px;">Total dibayar</td>
              <td style="padding:12px 0 0;text-align:right;font-weight:800;color:#0e7490;font-size:16px;">{total}</td>
            </tr>
          </table>
        </td></tr>
        <tr><td style="padding:16px 28px 28px;color:#64748b;font-size:12px;line-height:1.6;">
          Tombol tidak bisa diklik? Salin link ini ke browser:<br>
          <span style="word-break:break-all;color:#0f172a;">{url}</span>
        </td></tr>
      </table>
    </td></tr>
  </table>
</body></html>"#,
        brand = e(input.brand),
        first = e(first_name),
        order = e(input.order_number),
        url = e(input.access_url),
        rows = item_rows,
        total = e(&format_idr(input.total_amount)),
    );

    let mut lines = vec![format!("Pembayaran berhasil, {first_name}!"), format!("Pesanan: {}", input.order_number)];
    lines.extend(input.items.iter().map(|i| format!("- {} ({})", i.product_title, format_idr(i.total_price))));
    lines.push(format!("Total: {}", format_idr(input.total_amount)));
    lines.push(String::new());
    lines.push(format!("Buka akses produk: {}", input.access_url));
    lines.push("Link ini khusus untukmu, jangan dibagikan.".into());

    RenderedEmail { subject: format!("Akses produkmu sudah siap — {}", input.order_number), html, text: lines.join("\n") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_access_email() {
        let items = vec![EmailItem { product_title: "Ebook <Rust>".into(), product_type: "digital".into(), total_price: 99000.0 }];
        let r = render_access_email(&AccessEmailInput {
            brand: "Ling",
            order_number: "LNG-1",
            buyer_name: "Budi Santoso",
            total_amount: 99000.0,
            access_url: "https://x.test/access/LNG-1.abc",
            items: &items,
        });
        assert_eq!(r.subject, "Akses produkmu sudah siap — LNG-1");
        assert!(r.html.contains("Pembayaran berhasil, Budi!"));
        assert!(r.html.contains("Ebook &lt;Rust&gt;"));
        assert!(r.html.contains("File / link unduhan siap diakses"));
        assert!(r.html.contains("Rp\u{a0}99.000"));
        assert!(r.text.starts_with("Pembayaran berhasil, Budi!\nPesanan: LNG-1\n- Ebook <Rust> (Rp\u{a0}99.000)"));
        assert!(r.text.ends_with("Link ini khusus untukmu, jangan dibagikan."));

        let anon = render_access_email(&AccessEmailInput { buyer_name: "", ..AccessEmailInput {
            brand: "B", order_number: "N", buyer_name: "", total_amount: 0.0, access_url: "u", items: &[],
        } });
        assert!(anon.text.starts_with("Pembayaran berhasil, Kak!"));
    }

    #[test]
    fn sync_result_helpers() {
        assert_eq!(SyncResult::idempotent("paid"), SyncResult { found: true, idempotent: true, status: Some("paid".into()), simulated: false });
    }
}
