//! Response and cookie helpers shared by handlers.

use axum::Json;
use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;

/// JSON cached on Vercel's CDN: fresh for `s_maxage` seconds, then served stale while
/// revalidating for a day. Browsers always revalidate (`max-age=0`).
pub fn cdn_json<T: Serialize>(body: &T, s_maxage: u32) -> Response {
    let mut res = Json(body).into_response();
    let value = format!("public, max-age=0, s-maxage={s_maxage}, stale-while-revalidate=86400");
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_str(&value).unwrap());
    res
}

/// JSON that must never be cached (per-user or live data).
pub fn private_json<T: Serialize>(body: &T) -> Response {
    let mut res = Json(body).into_response();
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
    res
}

pub fn get_cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| urlencoding::decode(v).map(|s| s.into_owned()).unwrap_or_else(|_| v.to_string()))
}

pub struct CookieOpts<'a> {
    pub max_age: i64,
    pub path: &'a str,
    pub http_only: bool,
    pub same_site: &'a str,
}

impl Default for CookieOpts<'_> {
    fn default() -> Self {
        Self { max_age: 60 * 60 * 24 * 30, path: "/", http_only: true, same_site: "Lax" }
    }
}

/// Builds a `Set-Cookie` value. `Secure` is added outside local development.
pub fn set_cookie(name: &str, value: &str, opts: CookieOpts) -> HeaderValue {
    let secure = std::env::var("VERCEL").is_ok();
    let mut s = format!(
        "{}={}; Path={}; Max-Age={}; SameSite={}",
        name,
        urlencoding::encode(value),
        opts.path,
        opts.max_age,
        opts.same_site
    );
    if opts.http_only {
        s.push_str("; HttpOnly");
    }
    if secure {
        s.push_str("; Secure");
    }
    HeaderValue::from_str(&s).expect("cookie header")
}
