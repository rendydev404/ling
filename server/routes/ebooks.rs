//! Ebook reader & covers (port of `src/app/api/member/ebooks/[id]/*`, `src/app/api/reader/[id]`,
//! `src/app/api/ebooks/[id]/cover` and the data of `src/app/member/baca/[id]/page.tsx`).

use std::collections::HashMap;

use axum::Router;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde_json::{Value, json};

use super::admin::validate::*;
use super::member::token_from;
use crate::auth::{AuthUser, resolve_user};
use crate::drive;
use crate::ebook_files::get_ebook_files;
use crate::error::{ApiError, ApiResult};
use crate::http::{CookieOpts, get_cookie, private_json, set_cookie};
use crate::reader_token::{self, READER_TOKEN_TTL_SECONDS};
use crate::state::SharedState;
use crate::supabase::{Key, Supabase};

const DRIVE_THUMB_PREFIX: &str = "drive-thumb:";
const PASS_THROUGH: [HeaderName; 4] = [
    header::CONTENT_LENGTH,
    header::CONTENT_RANGE,
    header::ETAG,
    header::LAST_MODIFIED,
];

pub fn routes() -> Router<SharedState> {
    Router::new()
        .route("/member/ebooks/{id}/session", post(session))
        .route("/member/ebooks/{id}/progress", post(progress))
        .route("/member/ebooks/{id}/reader", get(reader_meta))
        .route("/member/ebooks/{id}/download", get(download))
        .route("/reader/{id}", get(reader_stream))
        .route("/ebooks/{id}/cover", get(cover))
}

fn not_found() -> ApiError {
    ApiError::not_found("Ebook tidak ditemukan.")
}

async fn can_read(
    db: &Supabase,
    key: Key,
    ebook_id: &str,
) -> Result<bool, crate::supabase::PgError> {
    db.rpc("can_read_ebook", json!({ "p_ebook": ebook_id }), key)
        .await
        .map(|v| v.as_bool().unwrap_or(false))
}

/// Checks the member owns the ebook, then sets the short-lived reading-pass cookie.
/// `{ ok, expiresIn }`.
async fn session(
    State(state): State<SharedState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    if !is_uuid(&id) {
        return Err(not_found());
    }
    let db = state.supa.as_ref().ok_or_else(not_found)?;
    let allowed = can_read(db, user.key(), &id)
        .await
        .map_err(|_| ApiError::internal("Gagal memeriksa akses."))?;
    if !allowed {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "Anda belum memiliki ebook ini.",
        ));
    }
    let token = reader_token::create(&id, &user.id)
        .ok_or_else(|| ApiError::unavailable("Server belum dikonfigurasi."))?;
    let path = reader_token::cookie_path(&id);
    let cookie = set_cookie(
        &reader_token::cookie_name(&id),
        &token,
        CookieOpts {
            max_age: READER_TOKEN_TTL_SECONDS,
            path: &path,
            http_only: true,
            same_site: "Strict",
        },
    );
    let mut res = private_json(&json!({ "ok": true, "expiresIn": READER_TOKEN_TTL_SECONDS }));
    res.headers_mut().insert(header::SET_COOKIE, cookie);
    Ok(res)
}

struct ProgressInput {
    page: i64,
    total: Option<i64>,
    bookmarks: Option<Vec<i64>>,
}

fn page_number(v: &Value) -> Option<i64> {
    let f = v.as_f64()?;
    (f.fract() == 0.0 && (1.0..=100000.0).contains(&f)).then_some(f as i64)
}

fn parse_progress(body: &[u8]) -> Option<ProgressInput> {
    let Some(Value::Object(o)) = parse_json(body) else {
        return None;
    };
    let page = page_number(o.get("page")?)?;
    let total = match o.get("total") {
        None | Some(Value::Null) => None,
        Some(v) => Some(page_number(v)?),
    };
    let bookmarks = match o.get("bookmarks") {
        None => None,
        Some(Value::Array(a)) if a.len() <= 500 => {
            let mut marks = a.iter().map(page_number).collect::<Option<Vec<_>>>()?;
            marks.sort_unstable();
            marks.dedup();
            Some(marks)
        }
        Some(_) => return None,
    };
    Some(ProgressInput {
        page,
        total,
        bookmarks,
    })
}

/// Saves last page / bookmarks. Accepts fetch JSON and `navigator.sendBeacon` text bodies; since
/// a beacon can't carry headers, the token may also come as `?access_token=`.
async fn progress(
    State(state): State<SharedState>,
    Path(id): Path<String>,
    Query(q): Query<HashMap<String, String>>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<Response> {
    let Some(db) = state.supa.as_ref().filter(|_| is_uuid(&id)) else {
        return Err(not_found());
    };
    let input =
        parse_progress(&body).ok_or_else(|| ApiError::bad_request("Data progres tidak valid."))?;
    let unauthorized = || ApiError::new(StatusCode::UNAUTHORIZED, "Silakan login dulu.");
    let token = token_from(&headers, &q).ok_or_else(unauthorized)?;
    let user = resolve_user(&state, &token)
        .await
        .ok_or_else(unauthorized)?;

    let mut row = json!({
        "user_id": user.id,
        "ebook_id": id,
        "last_page": input.total.map_or(input.page, |t| input.page.min(t)),
        "total_pages": input.total,
        "last_read_at": now_iso(),
    });
    if let Some(marks) = &input.bookmarks {
        row["bookmarks"] = json!(marks);
    }
    // RLS limits writes to the caller's own row.
    let save = db
        .from("ebook_reading_progress", user.key())
        .upsert(row, "user_id,ebook_id", false);
    let total = input.total.filter(|t| *t > 0);
    let entitled = async {
        match total {
            Some(_) => can_read(db, user.key(), &id).await.unwrap_or(false),
            None => false,
        }
    };
    let (saved, entitled) = tokio::join!(save, entitled);
    saved.map_err(|_| ApiError::internal("Gagal menyimpan progres."))?;

    // Auto-fill ebooks.page_count on first open, only for members who may read it (agreed fix).
    if let (Some(total), true) = (total, entitled) {
        let res = db
            .from("ebooks", Key::Service)
            .eq("id", &id)
            .is_null("page_count")
            .update(json!({ "page_count": total }))
            .await;
        if let Err(e) = res {
            eprintln!("[ebooks] page_count: {}", e.message);
        }
    }
    Ok(private_json(&json!({ "ok": true })))
}

/// `{ ebook: {id,title,author,page_count}, progress: {page, bookmarks} | null, watermark }`;
/// 403 `{ error, locked: true }` without access; 404 when missing.
async fn reader_meta(
    State(state): State<SharedState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    if !is_uuid(&id) {
        return Err(not_found());
    }
    let db = state.db()?;
    // Ebook rows are admin-only under RLS: metadata is read with the service role and only
    // returned after the entitlement check passes.
    let allowed = can_read(db, user.key(), &id);
    let ebook = db
        .from("ebooks", Key::Service)
        .select("id, title, author, page_count")
        .eq("id", &id)
        .maybe_single()
        .fetch();
    let progress = db
        .from("ebook_reading_progress", user.key())
        .select("last_page, bookmarks")
        .eq("user_id", &user.id)
        .eq("ebook_id", &id)
        .maybe_single()
        .fetch();
    let (allowed, ebook, progress) = tokio::join!(allowed, ebook, progress);

    let ebook = ebook.unwrap_or(Value::Null);
    if ebook.is_null() {
        return Err(not_found());
    }
    if !allowed.unwrap_or(false) {
        return Err(
            ApiError::new(StatusCode::FORBIDDEN, "Anda belum memiliki ebook ini.")
                .with_extra(json!({ "locked": true })),
        );
    }
    let progress = progress.ok().filter(|p| !p.is_null()).map(|p| {
        json!({
            "page": p.get("last_page").filter(|v| !v.is_null()).cloned().unwrap_or(json!(1)),
            "bookmarks": p.get("bookmarks").filter(|v| !v.is_null()).cloned().unwrap_or(json!([])),
        })
    });
    Ok(private_json(
        &json!({ "ebook": ebook, "progress": progress, "watermark": user.email }),
    ))
}

fn build_download_filename(title: &str) -> (String, String) {
    let cleaned: String = title
        .trim()
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\r' | '\n' => ' ',
            _ => c,
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let base = if cleaned.is_empty() {
        "ebook".to_string()
    } else {
        cleaned.chars().take(120).collect()
    };
    let utf8_name = if base.to_ascii_lowercase().ends_with(".pdf") {
        base
    } else {
        format!("{base}.pdf")
    };
    let ascii_name: String = utf8_name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.') { c } else { '_' })
        .collect();
    let ascii_fallback = if ascii_name.trim_matches(['_', ' ', '.']).is_empty() {
        "ebook.pdf".to_string()
    } else {
        ascii_name
    };
    (ascii_fallback, utf8_name)
}

/// Streams the ebook PDF as a file download for members who own it (or admins).
/// Accepts `Authorization: Bearer` or `?access_token=` so browser downloads work directly.
async fn download(
    State(state): State<SharedState>,
    Path(id): Path<String>,
    Query(q): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    if !is_uuid(&id) {
        return deny("Ebook tidak ditemukan.", StatusCode::NOT_FOUND);
    }
    let Some(db) = state.supa.as_ref() else {
        return deny("Layanan penyimpanan belum dikonfigurasi.", StatusCode::SERVICE_UNAVAILABLE);
    };
    let Some(token) = token_from(&headers, &q) else {
        return deny("Silakan login untuk mengunduh ebook.", StatusCode::UNAUTHORIZED);
    };
    let Some(user) = resolve_user(&state, &token).await else {
        return deny("Sesi berakhir. Silakan login kembali.", StatusCode::UNAUTHORIZED);
    };
    let allowed = can_read(db, user.key(), &id).await.unwrap_or(false);
    if !allowed {
        return deny("Anda belum memiliki ebook ini.", StatusCode::FORBIDDEN);
    }
    let Ok(Some(files)) = get_ebook_files(&state, &id).await else {
        return deny("Ebook tidak ditemukan.", StatusCode::NOT_FOUND);
    };

    let upstream = match drive::fetch_drive_media(&files.drive_file_id, None).await {
        Ok(u) => u,
        Err(e) => {
            eprintln!("[ebook-download] {}", e.message);
            return deny("File ebook sedang tidak bisa diunduh.", StatusCode::BAD_GATEWAY);
        }
    };

    let mime = if files.mime_type.is_empty() {
        "application/pdf".to_string()
    } else {
        files.mime_type.clone()
    };
    let length = upstream.headers().get(header::CONTENT_LENGTH).cloned();
    let (ascii_name, utf8_name) = build_download_filename(&files.title);
    let disposition = format!(
        "attachment; filename=\"{}\"; filename*=UTF-8''{}",
        ascii_name,
        urlencoding::encode(&utf8_name)
    );

    let mut res = Response::new(drive::body_of(upstream));
    let h = res.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&mime).unwrap_or(HeaderValue::from_static("application/pdf")),
    );
    if let Ok(cd) = HeaderValue::from_str(&disposition) {
        h.insert(header::CONTENT_DISPOSITION, cd);
    } else {
        h.insert(
            header::CONTENT_DISPOSITION,
            HeaderValue::from_static("attachment; filename=\"ebook.pdf\""),
        );
    }
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store, no-transform"),
    );
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(
        HeaderName::from_static("x-robots-tag"),
        HeaderValue::from_static("noindex, nofollow"),
    );
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    if let Some(len) = length {
        h.insert(header::CONTENT_LENGTH, len);
    }
    res
}

fn deny(message: &str, status: StatusCode) -> Response {
    let mut res = ApiError::new(status, message).into_response();
    res.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
}

fn valid_range(range: &str) -> bool {
    let Some(spec) = range.strip_prefix("bytes=") else {
        return false;
    };
    let Some((a, b)) = spec.split_once('-') else {
        return false;
    };
    a.chars().all(|c| c.is_ascii_digit()) && b.chars().all(|c| c.is_ascii_digit())
}

/// Streams the PDF (HTTP Range for lazy page loading) from Drive. Requires the reading-pass
/// cookie from `POST /api/member/ebooks/{id}/session`; never redirects to or reveals Drive.
async fn reader_stream(
    State(state): State<SharedState>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    if !is_uuid(&id) {
        return deny("Ebook tidak ditemukan.", StatusCode::NOT_FOUND);
    }
    // Only the in-page viewer may fetch this: block opening it as a tab/download, embedding it
    // elsewhere, and cross-site requests (browsers always send these headers on fetch).
    let hv = |name: &str| {
        headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string)
    };
    let (dest, site) = (hv("sec-fetch-dest"), hv("sec-fetch-site"));
    if dest.is_some_and(|d| d != "empty") || site.is_some_and(|s| s != "same-origin") {
        return deny(
            "Ebook hanya bisa dibaca melalui reader di Member Area.",
            StatusCode::FORBIDDEN,
        );
    }
    let cookie = get_cookie(&headers, &reader_token::cookie_name(&id));
    if reader_token::verify(&id, cookie.as_deref()).is_none() {
        return deny(
            "Sesi baca berakhir. Muat ulang halaman reader.",
            StatusCode::UNAUTHORIZED,
        );
    }
    let Ok(Some(files)) = get_ebook_files(&state, &id).await else {
        return deny("Ebook tidak ditemukan.", StatusCode::NOT_FOUND);
    };
    let range = hv("range");
    if range.as_deref().is_some_and(|r| !valid_range(r)) {
        return deny("Range tidak valid.", StatusCode::RANGE_NOT_SATISFIABLE);
    }

    let upstream = match drive::fetch_drive_media(&files.drive_file_id, range.as_deref()).await {
        Ok(u) => u,
        Err(e) => {
            eprintln!("[reader] {}", e.message);
            let status = if e.status == 416 {
                StatusCode::RANGE_NOT_SATISFIABLE
            } else {
                StatusCode::BAD_GATEWAY
            };
            return deny("File ebook sedang tidak bisa dibuka.", status);
        }
    };
    let status = upstream.status();
    let passed: Vec<(HeaderName, HeaderValue)> = PASS_THROUGH
        .iter()
        .filter_map(|n| upstream.headers().get(n).map(|v| (n.clone(), v.clone())))
        .collect();
    let mime = if files.mime_type.is_empty() {
        "application/pdf".to_string()
    } else {
        files.mime_type.clone()
    };

    let mut res = Response::new(drive::body_of(upstream));
    *res.status_mut() = status;
    let h = res.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&mime).unwrap_or(HeaderValue::from_static("application/pdf")),
    );
    h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    h.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("inline"),
    );
    // no-transform keeps compression from breaking byte ranges / Content-Length.
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store, no-transform"),
    );
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(
        HeaderName::from_static("x-robots-tag"),
        HeaderValue::from_static("noindex, nofollow"),
    );
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    for (name, value) in passed {
        h.insert(name, value);
    }
    res
}

fn is_allowed_supabase_cover_url(state: &SharedState, url: &str) -> bool {
    state
        .cfg
        .supabase_url
        .as_deref()
        .is_some_and(|base| url.starts_with(&format!("{base}/storage/v1/object/public/")))
}

/// Cover image proxied from Supabase Storage or Drive (thumbnail or image file), so the Drive id
/// never reaches the client. Empty 404 on any failure.
async fn cover(State(state): State<SharedState>, Path(id): Path<String>) -> Response {
    let missing = || StatusCode::NOT_FOUND.into_response();
    if !is_uuid(&id) {
        return missing();
    }
    let Some(cover_ref) = get_ebook_files(&state, &id)
        .await
        .ok()
        .flatten()
        .and_then(|f| f.cover_drive_file_id)
    else {
        return missing();
    };
    let upstream = if cover_ref.starts_with("http://") || cover_ref.starts_with("https://") {
        if !is_allowed_supabase_cover_url(&state, &cover_ref) {
            return missing();
        }
        match state.http.get(&cover_ref).send().await {
            Ok(r) if r.status().is_success() => r,
            _ => return missing(),
        }
    } else if let Some(thumb_id) = cover_ref.strip_prefix(DRIVE_THUMB_PREFIX) {
        match drive::fetch_drive_thumbnail(thumb_id).await {
            Ok(r) => r,
            Err(_) => return missing(),
        }
    } else {
        match drive::fetch_drive_media(&cover_ref, None).await {
            Ok(r) => r,
            Err(_) => return missing(),
        }
    };

    let content_type = upstream
        .headers()
        .get(header::CONTENT_TYPE)
        .cloned()
        .unwrap_or(HeaderValue::from_static("image/jpeg"));
    let length = upstream.headers().get(header::CONTENT_LENGTH).cloned();
    let mut res = Response::new(drive::body_of(upstream));
    let h = res.headers_mut();
    h.insert(header::CONTENT_TYPE, content_type);
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static(
            "public, max-age=86400, s-maxage=2592000, stale-while-revalidate=86400",
        ),
    );
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    if let Some(len) = length {
        h.insert(header::CONTENT_LENGTH, len);
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_progress_payloads() {
        let p = parse_progress(br#"{"page":12,"total":10,"bookmarks":[5,3,5]}"#).unwrap();
        assert_eq!((p.page, p.total), (12, Some(10)));
        assert_eq!(p.bookmarks, Some(vec![3, 5]));
        let p = parse_progress(br#"{"page":1,"total":null}"#).unwrap();
        assert_eq!((p.total, p.bookmarks), (None, None));
        assert!(parse_progress(br#"{"page":0}"#).is_none());
        assert!(parse_progress(br#"{"page":1.5}"#).is_none());
        assert!(parse_progress(br#"{"page":1,"bookmarks":null}"#).is_none());
        assert!(parse_progress(b"").is_none());
    }

    #[test]
    fn validates_range_headers() {
        assert!(valid_range("bytes=0-1023"));
        assert!(valid_range("bytes=1024-"));
        assert!(valid_range("bytes=-500"));
        assert!(!valid_range("bytes=0-1,5-9"));
        assert!(!valid_range("items=0-1"));
    }
}
