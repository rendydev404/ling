//! Short-lived, per-member reading pass (port of `src/lib/reader-token.ts`):
//! `"<userId>.<expSeconds>.<base64url HMAC-SHA256>"` bound to one ebook. Kept in an HttpOnly
//! cookie scoped to `/api/reader/<ebookId>`, so the many Range requests the PDF viewer makes are
//! authorized with one HMAC check instead of an auth + DB round-trip each.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use subtle::ConstantTimeEq;

pub const READER_TOKEN_TTL_SECONDS: i64 = 2 * 60 * 60;

/// `READER_TOKEN_SECRET` → `ORDER_ACCESS_SECRET` → service role key; at least 16 chars.
fn secret() -> Option<String> {
    [
        "READER_TOKEN_SECRET",
        "ORDER_ACCESS_SECRET",
        "SUPABASE_SERVICE_ROLE_KEY",
    ]
    .iter()
    .filter_map(|k| std::env::var(k).ok())
    .map(|v| v.trim().to_string())
    .find(|v| !v.is_empty())
    .filter(|v| v.len() >= 16)
}

fn now_seconds() -> i64 {
    chrono::Utc::now().timestamp()
}

fn sign(ebook_id: &str, user_id: &str, exp: i64, secret: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("hmac key");
    mac.update(format!("ebook-reader:{ebook_id}:{user_id}:{exp}").as_bytes());
    URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes())
}

/// `ling_rd_<first 32 hex chars of the id>`.
pub fn cookie_name(ebook_id: &str) -> String {
    let hex: String = ebook_id
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .take(32)
        .collect();
    format!("ling_rd_{hex}")
}

pub fn cookie_path(ebook_id: &str) -> String {
    format!("/api/reader/{ebook_id}")
}

pub fn create_with(secret: &str, ebook_id: &str, user_id: &str, now: i64) -> String {
    let exp = now + READER_TOKEN_TTL_SECONDS;
    format!("{user_id}.{exp}.{}", sign(ebook_id, user_id, exp, secret))
}

/// None when no secret is configured.
pub fn create(ebook_id: &str, user_id: &str) -> Option<String> {
    Some(create_with(&secret()?, ebook_id, user_id, now_seconds()))
}

pub fn verify_with(secret: &str, ebook_id: &str, token: Option<&str>, now: i64) -> Option<String> {
    let token = token?;
    let parts: Vec<&str> = token.split('.').collect();
    let [user_id, exp_raw, given] = parts.as_slice() else {
        return None;
    };
    let exp: i64 = exp_raw.parse().ok()?;
    if user_id.is_empty() || exp < now {
        return None;
    }
    let expected = sign(ebook_id, user_id, exp, secret);
    let ok: bool = given.as_bytes().ct_eq(expected.as_bytes()).into();
    ok.then(|| user_id.to_string())
}

/// Returns the user id when the pass is authentic, unexpired and for this ebook.
pub fn verify(ebook_id: &str, token: Option<&str>) -> Option<String> {
    verify_with(&secret()?, ebook_id, token, now_seconds())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "test-secret-for-reader-tokens-123";
    const EBOOK: &str = "0b6f2a8e-3c1d-4e5f-9a7b-1c2d3e4f5a6b";
    const OTHER: &str = "1c7f2a8e-3c1d-4e5f-9a7b-1c2d3e4f5a6b";
    const USER: &str = "11111111-2222-3333-4444-555555555555";
    const NOW: i64 = 1_800_000_000;

    #[test]
    fn round_trips_for_the_same_ebook() {
        let token = create_with(SECRET, EBOOK, USER, NOW);
        assert_eq!(
            verify_with(SECRET, EBOOK, Some(&token), NOW).as_deref(),
            Some(USER)
        );
    }

    #[test]
    fn is_bound_to_one_ebook() {
        let token = create_with(SECRET, EBOOK, USER, NOW);
        assert_eq!(verify_with(SECRET, OTHER, Some(&token), NOW), None);
    }

    #[test]
    fn expires() {
        let token = create_with(SECRET, EBOOK, USER, NOW);
        let ttl = READER_TOKEN_TTL_SECONDS;
        assert_eq!(
            verify_with(SECRET, EBOOK, Some(&token), NOW + ttl - 1).as_deref(),
            Some(USER)
        );
        assert_eq!(
            verify_with(SECRET, EBOOK, Some(&token), NOW + ttl + 1),
            None
        );
    }

    #[test]
    fn rejects_tampering_with_user_or_expiry() {
        let token = create_with(SECRET, EBOOK, USER, NOW);
        let parts: Vec<&str> = token.split('.').collect();
        let (exp, sig) = (parts[1], parts[2]);
        let other_user = format!("99999999-2222-3333-4444-555555555555.{exp}.{sig}");
        assert_eq!(verify_with(SECRET, EBOOK, Some(&other_user), NOW), None);
        let later = format!("{USER}.{}.{sig}", exp.parse::<i64>().unwrap() + 9999);
        assert_eq!(verify_with(SECRET, EBOOK, Some(&later), NOW), None);
        assert_eq!(verify_with(SECRET, EBOOK, Some("garbage"), NOW), None);
        assert_eq!(verify_with(SECRET, EBOOK, None, NOW), None);
    }

    #[test]
    fn matches_node_base64url_hmac() {
        // Node: crypto.createHmac("sha256", SECRET).update("ebook-reader:<EBOOK>:<USER>:1800007200").digest("base64url")
        let sig = sign(EBOOK, USER, NOW + READER_TOKEN_TTL_SECONDS, SECRET);
        assert_eq!(sig, "CWz_Pm85_zFt3NFiaXRY7XkZbArflpzVamz9YXv2WG0");
        assert_eq!(
            create_with(SECRET, EBOOK, USER, NOW),
            format!("{USER}.1800007200.CWz_Pm85_zFt3NFiaXRY7XkZbArflpzVamz9YXv2WG0")
        );
    }

    #[test]
    fn uses_a_cookie_name_derived_from_the_ebook_id() {
        assert_eq!(
            cookie_name(EBOOK),
            "ling_rd_0b6f2a8e3c1d4e5f9a7b1c2d3e4f5a6b"
        );
        assert_eq!(cookie_path(EBOOK), format!("/api/reader/{EBOOK}"));
    }
}
