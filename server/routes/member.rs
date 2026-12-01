//! Member area & course portal (port of `src/app/api/member/profile`, `src/app/api/portal/**`
//! and the server-side data of `src/app/member/(area)/**` and `src/app/portal/course/[slug]`).
//! Everything runs with the member's own token so RLS applies exactly as before.

use std::collections::HashMap;

use axum::Router;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use serde_json::{Value, json};

use super::admin::validate::*;
use crate::auth::{AuthUser, resolve_user};
use crate::error::{ApiError, ApiResult};
use crate::http::private_json;
use crate::member_data as md;
use crate::state::SharedState;
use crate::storefront;

pub fn routes() -> Router<SharedState> {
    Router::new()
        .route("/member/profile", put(put_profile))
        .route("/member/dashboard", get(dashboard))
        .route("/member/library", get(library))
        .route("/member/orders", get(orders))
        .route("/member/courses", get(courses))
        .route("/member/memberships", get(memberships))
        .route("/member/schedule", get(schedule))
        .route("/member/digital", get(digital))
        .route("/portal/course/progress", post(course_progress))
        .route("/portal/course/{slug}", get(course))
        .route("/portal/download/{asset_id}", get(download))
}

/// Bearer header, else `?access_token=` (browser navigations and `sendBeacon` can't set headers).
pub(crate) fn token_from(headers: &HeaderMap, query: &HashMap<String, String>) -> Option<String> {
    let header_token = headers
        .get(header::AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .and_then(|h| {
            h.strip_prefix("Bearer ")
                .or_else(|| h.strip_prefix("bearer "))
        })
        .map(|t| t.trim().to_string());
    header_token
        .or_else(|| query.get("access_token").map(|t| t.trim().to_string()))
        .filter(|t| !t.is_empty())
}

/// 302 to `url`, never cached, no referrer leaked to the target.
pub(crate) fn redirect_found(url: &str) -> ApiResult<Response> {
    let location = HeaderValue::from_str(url)
        .map_err(|_| ApiError::internal("Tautan unduhan tidak valid."))?;
    let mut res = StatusCode::FOUND.into_response();
    let h = res.headers_mut();
    h.insert(header::LOCATION, location);
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    Ok(res)
}

async fn put_profile(
    State(state): State<SharedState>,
    user: AuthUser,
    body: Bytes,
) -> ApiResult<Response> {
    let db = state.db()?;
    let o = body_object(&body, "Data tidak valid.")?;
    let full_name = string(&o, "full_name", 2, 120, true)
        .ok()
        .and_then(Opt::into_option)
        .ok_or_else(|| ApiError::bad_request("Nama lengkap harus 2-120 karakter."))?;
    let phone = string(&o, "phone", 0, 20, true)
        .map_err(|_| ApiError::bad_request("Nomor HP tidak valid"))?
        .into_option();
    if phone.as_deref().is_some_and(|p| {
        !p.chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '+' | '-') || c.is_whitespace())
    }) {
        return Err(ApiError::bad_request("Nomor HP tidak valid"));
    }
    db.from("profiles", user.key())
        .eq("id", &user.id)
        .update(json!({ "full_name": full_name, "phone": phone.filter(|p| !p.is_empty()), "updated_at": now_iso() }))
        .await
        .map_err(|_| ApiError::internal("Gagal menyimpan profil."))?;
    Ok(private_json(&json!({ "ok": true })))
}

/// `{ library, orders (latest 5), courses, memberships, schedule: { bookings, tickets } }`.
async fn dashboard(State(state): State<SharedState>, user: AuthUser) -> ApiResult<Response> {
    let db = state.db()?;
    let (library, orders, courses, memberships, schedule) = tokio::join!(
        md::get_member_library(db, user.key()),
        md::get_member_orders(db, user.key(), &user.id, 5),
        md::get_member_courses(db, user.key(), &user.id),
        md::get_member_memberships(db, user.key(), &user.id),
        md::get_member_schedule(db, user.key(), &user.id),
    );
    Ok(private_json(&json!({
        "library": library,
        "orders": orders,
        "courses": courses,
        "memberships": memberships,
        "schedule": schedule,
    })))
}

async fn library(State(state): State<SharedState>, user: AuthUser) -> ApiResult<Response> {
    let db = state.db()?;
    Ok(private_json(
        &json!({ "library": md::get_member_library(db, user.key()).await }),
    ))
}

async fn orders(State(state): State<SharedState>, user: AuthUser) -> ApiResult<Response> {
    let db = state.db()?;
    Ok(private_json(
        &json!({ "orders": md::get_member_orders(db, user.key(), &user.id, 50).await }),
    ))
}

async fn courses(State(state): State<SharedState>, user: AuthUser) -> ApiResult<Response> {
    let db = state.db()?;
    Ok(private_json(
        &json!({ "courses": md::get_member_courses(db, user.key(), &user.id).await }),
    ))
}

async fn memberships(State(state): State<SharedState>, user: AuthUser) -> ApiResult<Response> {
    let db = state.db()?;
    Ok(private_json(
        &json!({ "memberships": md::get_member_memberships(db, user.key(), &user.id).await }),
    ))
}

/// `{ bookings, tickets }`.
async fn schedule(State(state): State<SharedState>, user: AuthUser) -> ApiResult<Response> {
    let db = state.db()?;
    Ok(private_json(
        &md::get_member_schedule(db, user.key(), &user.id).await,
    ))
}

/// `{ assets }`.
async fn digital(State(state): State<SharedState>, user: AuthUser) -> ApiResult<Response> {
    let db = state.db()?;
    Ok(private_json(
        &json!({ "assets": md::get_member_digital_assets(db, user.key()).await }),
    ))
}

/// `{ product, sections, completedLessonIds, isDemoMode }`; 404 unless the slug is a course.
async fn course(
    State(state): State<SharedState>,
    user: AuthUser,
    Path(slug): Path<String>,
) -> ApiResult<Response> {
    let db = state.db()?;
    let not_found = || ApiError::not_found("Kelas tidak ditemukan");
    let bundle = match storefront::get_product_by_slug(&state, &slug).await {
        Ok(b) => b,
        Err(e) if e.status == StatusCode::NOT_FOUND => return Err(not_found()),
        Err(e) => return Err(e),
    };
    let product = bundle.get("product").cloned().unwrap_or(Value::Null);
    if product.get("type").and_then(Value::as_str) != Some("course") {
        return Err(not_found());
    }
    let product_id = product
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let completed: Vec<Value> = db
        .from("course_lesson_progress", user.key())
        .select("lesson_id")
        .eq("user_id", &user.id)
        .eq("product_id", product_id)
        .rows()
        .await
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| p.get("lesson_id").cloned())
        .collect();
    Ok(private_json(&json!({
        "product": product,
        "sections": bundle.get("courseSections").cloned().unwrap_or_else(|| json!([])),
        "completedLessonIds": completed,
        "isDemoMode": bundle.get("isDemoMode").cloned().unwrap_or(Value::Bool(false)),
    })))
}

async fn course_progress(
    State(state): State<SharedState>,
    user: AuthUser,
    body: Bytes,
) -> ApiResult<Response> {
    let db = state.db()?;
    let invalid = || ApiError::bad_request("Payload tidak valid");
    let o = body_object(&body, "Payload tidak valid")?;
    let uuid_field = |k: &str| {
        o.get(k)
            .and_then(Value::as_str)
            .filter(|s| is_uuid(s))
            .map(str::to_string)
    };
    let (Some(product_id), Some(lesson_id)) = (uuid_field("productId"), uuid_field("lessonId"))
    else {
        return Err(invalid());
    };
    let completed = o
        .get("completed")
        .and_then(Value::as_bool)
        .ok_or_else(invalid)?;

    let res = if completed {
        db.from("course_lesson_progress", user.key())
            .upsert(
                json!({ "user_id": user.id, "product_id": product_id, "lesson_id": lesson_id }),
                "user_id,lesson_id",
                false,
            )
            .await
            .map(|_| ())
    } else {
        db.from("course_lesson_progress", user.key())
            .eq("user_id", &user.id)
            .eq("lesson_id", &lesson_id)
            .delete()
            .await
    };
    if let Err(e) = res {
        eprintln!("[portal] course progress: {}", e.message);
    }
    Ok(private_json(&json!({ "ok": true })))
}

/// 302 to the asset (external link, or a 5-minute signed Storage URL).
async fn download(
    State(state): State<SharedState>,
    Path(asset_id): Path<String>,
    Query(q): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let Some(db) = state.supa.as_ref() else {
        return Ok(private_json(
            &json!({ "message": "Mode pratinjau: Sambungkan Supabase Storage untuk mengunduh file private bucket." }),
        ));
    };
    let unauthorized = || {
        ApiError::new(
            StatusCode::UNAUTHORIZED,
            "Silakan login untuk mengunduh file.",
        )
    };
    let token = token_from(&headers, &q).ok_or_else(unauthorized)?;
    let user = resolve_user(&state, &token)
        .await
        .ok_or_else(unauthorized)?;

    // RLS returns the asset only if the member bought it (paid) or is admin.
    let asset = db
        .from("product_digital_assets", user.key())
        .select("id, asset_type, storage_path, external_url")
        .eq("id", &asset_id)
        .maybe_single()
        .fetch()
        .await
        .unwrap_or(Value::Null);
    if asset.is_null() {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "Akses unduhan tidak ditemukan.",
        ));
    }
    let field = |k: &str| {
        asset
            .get(k)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
    };
    if field("asset_type") == Some("external_url")
        && let Some(url) = field("external_url")
    {
        return redirect_found(url);
    }
    let path = field("storage_path").ok_or_else(|| ApiError::not_found("File belum diunggah."))?;
    if !db.has_service_key() {
        return Err(ApiError::unavailable("Storage service unavailable"));
    }
    let signed = db
        .storage_signed_url("digital-assets", path, 300, false)
        .await
        .map_err(|_| ApiError::internal("Gagal membuat tautan unduhan sementara."))?;
    redirect_found(&signed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_prefers_header_then_query() {
        let mut h = HeaderMap::new();
        let mut q = HashMap::new();
        assert_eq!(token_from(&h, &q), None);
        q.insert("access_token".to_string(), "from-query".to_string());
        assert_eq!(token_from(&h, &q).as_deref(), Some("from-query"));
        h.insert(
            header::AUTHORIZATION,
            HeaderValue::from_static("Bearer from-header"),
        );
        assert_eq!(token_from(&h, &q).as_deref(), Some("from-header"));
    }

    #[test]
    fn redirects_with_302() {
        let res = redirect_found("https://example.com/file.pdf").unwrap();
        assert_eq!(res.status(), StatusCode::FOUND);
        assert_eq!(
            res.headers()[header::LOCATION],
            "https://example.com/file.pdf"
        );
    }
}
