//! Stateless, unguessable access links for paid orders: `"<orderNumber>.<hmac>"`
//! (port of `src/lib/order-access.ts`). Signed with `ORDER_ACCESS_SECRET`, falling back to the
//! service-role key (already secret); either must be at least 16 characters.

use base64::Engine;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use subtle::ConstantTimeEq;

fn secret() -> Option<String> {
    let pick = |name: &str| std::env::var(name).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    pick("ORDER_ACCESS_SECRET").or_else(|| pick("SUPABASE_SERVICE_ROLE_KEY")).filter(|s| s.chars().count() >= 16)
}

fn sign(order_number: &str, secret: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("hmac key");
    mac.update(format!("order-access:{order_number}").as_bytes());
    let sig = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
    sig[..32].to_string()
}

pub fn create_access_token_with(order_number: &str, secret: &str) -> String {
    format!("{order_number}.{}", sign(order_number, secret))
}

pub fn create_access_token(order_number: &str) -> Option<String> {
    secret().map(|s| create_access_token_with(order_number, &s))
}

/// Returns the order number when the token (optionally URI-encoded) is authentic.
pub fn verify_access_token_with(token: &str, secret: &str) -> Option<String> {
    if token.is_empty() {
        return None;
    }
    let decoded = urlencoding::decode(token).map(|c| c.into_owned()).unwrap_or_else(|_| token.to_string());
    let dot = decoded.rfind('.')?;
    if dot == 0 {
        return None;
    }
    let order_number = &decoded[..dot];
    let given = &decoded.as_bytes()[dot + 1..];
    let expected = sign(order_number, secret);
    let expected = expected.as_bytes();
    (given.len() == expected.len() && bool::from(given.ct_eq(expected))).then(|| order_number.to_string())
}

pub fn verify_access_token(token: &str) -> Option<String> {
    verify_access_token_with(token, &secret()?)
}

/// `ling_acc_<orderNumber>` with anything outside `[A-Za-z0-9_-]` stripped.
pub fn access_cookie_name(order_number: &str) -> String {
    let clean: String = order_number.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').collect();
    format!("ling_acc_{clean}")
}

pub fn build_access_url(app_url: &str, order_number: &str) -> Option<String> {
    let token = create_access_token(order_number)?;
    Some(format!("{}/access/{}", app_url.trim_end_matches('/'), urlencoding::encode(&token)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "test-secret-at-least-16";

    #[test]
    fn round_trips_and_rejects_tampering() {
        let token = create_access_token_with("LNG-261124-K7Q2M", SECRET);
        let sig = token.split('.').nth(1).unwrap();
        assert_eq!(sig.len(), 32);
        assert_eq!(verify_access_token_with(&token, SECRET).as_deref(), Some("LNG-261124-K7Q2M"));
        let encoded = urlencoding::encode(&token).into_owned();
        assert_eq!(verify_access_token_with(&encoded, SECRET).as_deref(), Some("LNG-261124-K7Q2M"));
        assert_eq!(verify_access_token_with(&token.replace("K7Q2M", "K7Q2N"), SECRET), None);
        assert_eq!(verify_access_token_with("LNG-261124-K7Q2M", SECRET), None);
        assert_eq!(verify_access_token_with(&format!("{token}x"), SECRET), None);
        assert_eq!(verify_access_token_with(&token, "another-secret-16chars"), None);
        assert_eq!(verify_access_token_with("", SECRET), None);
        assert_eq!(verify_access_token_with(".abc", SECRET), None);
    }

    #[test]
    fn matches_node_base64url_hmac() {
        // crypto.createHmac("sha256","test-secret-at-least-16").update("order-access:LNG-1").digest("base64url").slice(0,32)
        let mut mac = Hmac::<Sha256>::new_from_slice(SECRET.as_bytes()).unwrap();
        mac.update(b"order-access:LNG-1");
        let full = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
        assert_eq!(create_access_token_with("LNG-1", SECRET), format!("LNG-1.{}", &full[..32]));
        assert!(!full.contains('=') && !full.contains('+') && !full.contains('/'));
    }

    #[test]
    fn cookie_name_is_sanitized() {
        assert_eq!(access_cookie_name("LNG-261124-K7Q2M"), "ling_acc_LNG-261124-K7Q2M");
        assert_eq!(access_cookie_name("a b;c"), "ling_acc_abc");
    }
}
