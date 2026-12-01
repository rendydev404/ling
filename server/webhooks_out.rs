//! Outbound webhooks to the store owner's automations (port of `src/lib/webhooks.ts`).

use std::time::Duration;

use futures_util::future::join_all;
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;

use crate::state::SharedState;
use crate::supabase::Key;
use crate::utils::now_iso;

/// HMAC-SHA256 of the raw body, hex encoded (header `X-Ling-Signature`).
pub fn sign_payload(body: &str, secret: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("hmac key");
    mac.update(body.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

/// Sends `event` to every active webhook subscribed to it and logs each delivery.
/// Never fails: delivery problems end up in `webhook_logs`.
pub async fn dispatch(state: &SharedState, event: &str, data: Value) {
    let Some(db) = state.supa.as_ref() else { return };
    let hooks = db
        .from("outbound_webhooks", Key::Service)
        .select("id, target_url, secret_key, events")
        .eq("is_active", true)
        .contains("events", &[event])
        .limit(20)
        .rows()
        .await
        .unwrap_or_default();
    if hooks.is_empty() {
        return;
    }
    let body = json!({ "event": event, "timestamp": now_iso(), "data": data }).to_string();

    let deliveries = hooks.iter().map(|wh| {
        let body = body.clone();
        async move {
            let url = wh["target_url"].as_str().unwrap_or_default();
            let signature = sign_payload(&body, wh["secret_key"].as_str().unwrap_or_default());
            let (status, response_body, success) = match state
                .http
                .post(url)
                .header("Content-Type", "application/json")
                .header("X-Ling-Event", event)
                .header("X-Ling-Signature", signature)
                .body(body)
                .timeout(Duration::from_secs(8))
                .send()
                .await
            {
                Ok(res) => {
                    let status = res.status();
                    let text = res.text().await.unwrap_or_default();
                    (Some(status.as_u16()), text.chars().take(500).collect::<String>(), status.is_success())
                }
                Err(e) => (None, e.to_string(), false),
            };
            let _ = db
                .from("webhook_logs", Key::Service)
                .insert(json!({
                    "webhook_id": wh["id"],
                    "event_name": event,
                    "response_status": status,
                    "response_body": response_body,
                    "success": success,
                }))
                .await;
        }
    });
    join_all(deliveries).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_deterministically() {
        let payload = r#"{"event":"order.paid","total":99000}"#;
        let a = sign_payload(payload, "my-secret");
        assert_eq!(a, sign_payload(payload, "my-secret"));
        assert_eq!(a.len(), 64);
        assert_ne!(a, sign_payload(payload, "other"));
        // RFC 4231 test case 2
        assert_eq!(
            sign_payload("what do ya want for nothing?", "Jefe"),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }
}
