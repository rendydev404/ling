//! Affiliate API (port of `src/app/api/affiliate/**` and `src/app/affiliate/page.tsx`).

use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use rand::Rng;
use serde_json::{Value, json};

use super::admin::validate::*;
use crate::auth::AuthUser;
use crate::error::{ApiError, ApiResult};
use crate::http::private_json;
use crate::member_data::as_f64;
use crate::state::SharedState;
use crate::storefront;
use crate::supabase::Key;

const AFFILIATE_COLS: &str = "id, user_id, referral_code, status, commission_rate_override, total_clicks, total_conversions, total_earned, total_paid_out, created_at";

pub fn routes() -> Router<SharedState> {
    Router::new()
        .route("/affiliate/me", get(me))
        .route("/affiliate/register", post(register))
        .route("/affiliate/payout", post(payout))
}

/// Port of `isAffiliateProgramEnabled`: explicit flag, then `seo_config.affiliateProgramEnabled`,
/// default on.
pub(crate) fn program_enabled(settings: &Value) -> bool {
    if settings.is_null() {
        return true;
    }
    if let Some(b) = settings
        .get("affiliate_program_enabled")
        .and_then(Value::as_bool)
    {
        return b;
    }
    settings
        .get("seo_config")
        .and_then(|s| s.get("affiliateProgramEnabled"))
        .and_then(Value::as_bool)
        .unwrap_or(true)
}

/// Port of `generateReferralCode(name)`: up to 6 A-Z/0-9 chars (padded with X to 4) + 3 digits.
fn referral_code_from(name: &str) -> String {
    let mut base: String = name
        .to_uppercase()
        .chars()
        .filter(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        .take(6)
        .collect();
    while base.len() < 4 {
        base.push('X');
    }
    format!("{base}{}", rand::thread_rng().gen_range(100..1000))
}

/// `{ affiliate | null, products, programEnabled, settings }` — the SPA redirects to the join page
/// when `affiliate` is null and home when `programEnabled` is false.
async fn me(State(state): State<SharedState>, user: AuthUser) -> ApiResult<Response> {
    let db = state.db()?;
    let aff = db
        .from("affiliates", user.key())
        .select(AFFILIATE_COLS)
        .eq("user_id", &user.id)
        .maybe_single()
        .fetch();
    let (bundle, aff) = tokio::join!(storefront::get_storefront_bundle(&state), aff);
    let bundle = bundle?;
    let settings = bundle.get("settings").cloned().unwrap_or(Value::Null);
    Ok(private_json(&json!({
        "affiliate": aff.unwrap_or(Value::Null),
        "products": bundle.get("products").cloned().unwrap_or_else(|| json!([])),
        "programEnabled": program_enabled(&settings),
        "settings": settings,
    })))
}

/// `{ ok, referral_code }`.
async fn register(
    State(state): State<SharedState>,
    user: AuthUser,
    body: Bytes,
) -> ApiResult<Response> {
    let db = state.db()?;
    let invalid = || ApiError::bad_request("Kode referral harus 4-20 huruf/angka.");
    let o = match parse_json(&body) {
        None => Obj::new(),
        Some(Value::Object(o)) => o,
        Some(_) => return Err(invalid()),
    };
    let requested = not_null(
        string(&o, "referralCode", 4, 20, false).map_err(|_| invalid())?,
        "referralCode",
    )
    .map_err(|_| invalid())?;
    if requested.as_deref().is_some_and(|c| {
        !c.chars()
            .all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit())
    }) {
        return Err(invalid());
    }

    let settings = db
        .from("store_settings", Key::Service)
        .select("affiliate_auto_approve, seo_config")
        .eq("singleton_key", "primary")
        .maybe_single()
        .fetch()
        .await
        .unwrap_or(Value::Null);
    if settings
        .get("seo_config")
        .and_then(|s| s.get("affiliateProgramEnabled"))
        .and_then(Value::as_bool)
        == Some(false)
    {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "Program affiliate sedang dinonaktifkan oleh pemilik toko.",
        ));
    }

    let code = requested.filter(|c| !c.is_empty()).unwrap_or_else(|| {
        let name = if user.email.is_empty() {
            "PARTNER"
        } else {
            user.email.as_str()
        };
        referral_code_from(name)
    });
    let status = if settings
        .get("affiliate_auto_approve")
        .and_then(Value::as_bool)
        == Some(false)
    {
        "pending"
    } else {
        "active"
    };
    let res = db
        .from("affiliates", Key::Service)
        .upsert(
            json!({ "user_id": user.id, "referral_code": code, "status": status }),
            "user_id",
            false,
        )
        .await;
    if res.is_err() {
        return Err(ApiError::conflict(
            "Kode referral sudah digunakan. Coba kode lain.",
        ));
    }
    Ok(private_json(&json!({ "ok": true, "referral_code": code })))
}

/// Commission payout request. `{ ok }` (201).
async fn payout(
    State(state): State<SharedState>,
    user: AuthUser,
    body: Bytes,
) -> ApiResult<Response> {
    let db = state.db()?;
    let o = body_object(&body, "Data pencairan tidak valid.")?;
    let parsed = (|| -> VResult<_> {
        Ok((
            req(number(&o, "amount", false, |n| n >= 50000.0)?, "amount")?,
            req(string(&o, "bank_name", 2, 60, false)?, "bank_name")?,
            req(
                string(&o, "bank_account_number", 5, 40, false)?,
                "bank_account_number",
            )?,
            req(
                string(&o, "bank_account_holder", 2, 100, false)?,
                "bank_account_holder",
            )?,
        ))
    })();
    let (amount, bank_name, account_number, holder) =
        parsed.map_err(|_| ApiError::bad_request("Data pencairan tidak valid."))?;

    let aff = db
        .from("affiliates", Key::Service)
        .select("id, total_earned, total_paid_out")
        .eq("user_id", &user.id)
        .maybe_single()
        .fetch()
        .await?;
    if aff.is_null() {
        return Err(ApiError::not_found("Akun affiliate tidak ditemukan."));
    }
    let available = as_f64(aff.get("total_earned")) - as_f64(aff.get("total_paid_out"));
    if amount > available {
        return Err(ApiError::bad_request("Saldo komisi tidak mencukupi."));
    }
    db.from("affiliate_payouts", Key::Service)
        .insert(json!({
            "affiliate_id": aff.get("id"),
            "amount": crate::member_data::f64_json(amount),
            "bank_name": bank_name,
            "bank_account_number": account_number,
            "bank_account_holder": holder,
            "status": "requested",
        }))
        .await?;
    Ok(with_status(StatusCode::CREATED, &json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn program_flag_precedence() {
        assert!(program_enabled(&Value::Null));
        assert!(program_enabled(&json!({})));
        assert!(!program_enabled(
            &json!({ "seo_config": { "affiliateProgramEnabled": false } })
        ));
        assert!(program_enabled(
            &json!({ "affiliate_program_enabled": true, "seo_config": { "affiliateProgramEnabled": false } })
        ));
    }

    #[test]
    fn referral_codes_look_like_the_old_ones() {
        let code = referral_code_from("rendy.dev@mail.com");
        assert!(code.starts_with("RENDYD"));
        assert_eq!(code.len(), 9);
        let short = referral_code_from("a@");
        assert!(short.starts_with("AXXX"));
        assert!(
            short[4..]
                .parse::<u32>()
                .is_ok_and(|n| (100..1000).contains(&n))
        );
    }
}
