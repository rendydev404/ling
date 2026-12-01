//! Transactional email (port of `src/lib/email.ts`). Two transports, picked by env:
//! - SMTP (e.g. Gmail): `SMTP_USER` + `SMTP_PASS` (+ optional `SMTP_HOST`/`SMTP_PORT`, default
//!   smtp.gmail.com:465 with implicit TLS). SMTP wins when both are set.
//! - Resend HTTP API: `RESEND_API_KEY` + `EMAIL_FROM` on a domain verified in Resend.

use std::time::Duration;

use lettre::message::{Mailbox, MultiPart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use reqwest::Client;
use serde_json::json;

fn is_placeholder(v: Option<&str>) -> bool {
    match v {
        None => true,
        Some(s) => s.trim().is_empty() || s.contains("xxxx"),
    }
}

/// Snapshot of the email-related environment (pure functions take this, so tests need no env).
#[derive(Debug, Clone, Default)]
pub struct EmailEnv {
    pub smtp_user: Option<String>,
    pub smtp_pass: Option<String>,
    pub smtp_host: Option<String>,
    pub smtp_port: Option<String>,
    pub resend_api_key: Option<String>,
    pub email_from: Option<String>,
    pub email_reply_to: Option<String>,
}

impl EmailEnv {
    pub fn from_env() -> Self {
        let get = |k: &str| std::env::var(k).ok();
        Self {
            smtp_user: get("SMTP_USER"),
            smtp_pass: get("SMTP_PASS"),
            smtp_host: get("SMTP_HOST"),
            smtp_port: get("SMTP_PORT"),
            resend_api_key: get("RESEND_API_KEY"),
            email_from: get("EMAIL_FROM"),
            email_reply_to: get("EMAIL_REPLY_TO"),
        }
    }

    pub fn smtp_configured(&self) -> bool {
        !is_placeholder(self.smtp_user.as_deref()) && !is_placeholder(self.smtp_pass.as_deref())
    }

    pub fn resend_configured(&self) -> bool {
        !is_placeholder(self.resend_api_key.as_deref()) && !is_placeholder(self.email_from.as_deref())
    }

    pub fn configured(&self) -> bool {
        self.smtp_configured() || self.resend_configured()
    }

    /// Gmail rewrites any other From address to the account, so with SMTP the address is always
    /// `SMTP_USER`; a display name from `EMAIL_FROM` ("Nama Toko" or "Nama Toko <addr>") is kept.
    pub fn resolve_from_address(&self) -> String {
        let from = self.email_from.as_deref().map(str::trim).filter(|s| !s.is_empty());
        if self.smtp_configured() {
            let user = self.smtp_user.as_deref().unwrap_or("").trim().to_string();
            let Some(from) = from else { return user };
            let name = if let Some(i) = from.find('<') {
                let n = from[..i].trim();
                let n = n.strip_prefix('"').unwrap_or(n);
                n.strip_suffix('"').unwrap_or(n).to_string()
            } else if from.contains('@') {
                String::new()
            } else {
                from.to_string()
            };
            return if name.is_empty() { user } else { format!("\"{}\" <{user}>", name.replace('"', "")) };
        }
        from.unwrap_or("").to_string()
    }

    fn smtp_port_num(&self) -> u16 {
        self.smtp_port.as_deref().and_then(|p| p.trim().parse().ok()).filter(|p| *p > 0).unwrap_or(465)
    }
}

pub fn is_configured() -> bool {
    EmailEnv::from_env().configured()
}

pub fn resolve_from_address() -> String {
    EmailEnv::from_env().resolve_from_address()
}

pub struct EmailMessage<'a> {
    pub to: &'a str,
    pub subject: &'a str,
    pub html: &'a str,
    pub text: &'a str,
    pub reply_to: Option<&'a str>,
}

#[derive(Debug)]
pub struct SendOutcome {
    pub ok: bool,
    pub skipped: bool,
    pub error: Option<String>,
}

impl SendOutcome {
    fn ok() -> Self {
        Self { ok: true, skipped: false, error: None }
    }
    fn err(e: impl Into<String>) -> Self {
        Self { ok: false, skipped: false, error: Some(e.into()) }
    }
}

pub async fn send_email(http: &Client, msg: &EmailMessage<'_>) -> SendOutcome {
    let env = EmailEnv::from_env();
    let reply_to = msg
        .reply_to
        .map(str::to_string)
        .or_else(|| env.email_reply_to.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string));

    if env.smtp_configured() {
        return match send_smtp(&env, msg, reply_to.as_deref()).await {
            Ok(()) => SendOutcome::ok(),
            Err(e) => {
                eprintln!("[email] SMTP gagal: {e}");
                SendOutcome::err(e)
            }
        };
    }

    if !env.resend_configured() {
        eprintln!("[email] Pengirim email belum diatur (SMTP_* atau RESEND_API_KEY), email dilewati: {}", msg.subject);
        return SendOutcome { ok: false, skipped: true, error: None };
    }

    let mut body = json!({
        "from": env.resolve_from_address(),
        "to": [msg.to],
        "subject": msg.subject,
        "html": msg.html,
        "text": msg.text,
    });
    if let Some(r) = reply_to {
        body["reply_to"] = json!(r);
    }
    let res = http
        .post("https://api.resend.com/emails")
        .bearer_auth(env.resend_api_key.as_deref().unwrap_or("").trim())
        .json(&body)
        .timeout(Duration::from_secs(10))
        .send()
        .await;
    match res {
        Ok(r) if r.status().is_success() => SendOutcome::ok(),
        Ok(r) => {
            let status = r.status().as_u16();
            let text: String = r.text().await.unwrap_or_default().chars().take(300).collect();
            eprintln!("[email] Resend gagal: {status} {text}");
            SendOutcome::err(format!("{status}: {text}"))
        }
        Err(e) => {
            eprintln!("[email] Resend error: {e}");
            SendOutcome::err(e.to_string())
        }
    }
}

async fn send_smtp(env: &EmailEnv, msg: &EmailMessage<'_>, reply_to: Option<&str>) -> Result<(), String> {
    let host = env.smtp_host.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or("smtp.gmail.com").to_string();
    let port = env.smtp_port_num();
    let user = env.smtp_user.as_deref().unwrap_or("").trim().to_string();
    // Google shows App Passwords with spaces ("abcd efgh ..."); they work either way
    let pass: String = env.smtp_pass.as_deref().unwrap_or("").chars().filter(|c| !c.is_whitespace()).collect();

    let from: Mailbox = env.resolve_from_address().parse().map_err(|e| format!("Alamat pengirim tidak valid: {e}"))?;
    let to: Mailbox = msg.to.parse().map_err(|e| format!("Alamat tujuan tidak valid: {e}"))?;
    let mut builder = Message::builder().from(from).to(to).subject(msg.subject);
    if let Some(mb) = reply_to.and_then(|r| r.parse::<Mailbox>().ok()) {
        builder = builder.reply_to(mb);
    }
    let email = builder
        .multipart(MultiPart::alternative_plain_html(msg.text.to_string(), msg.html.to_string()))
        .map_err(|e| e.to_string())?;

    let tls_params = TlsParameters::new(host.clone()).map_err(|e| e.to_string())?;
    // nodemailer: `secure: port === 465` (implicit TLS); otherwise STARTTLS when offered.
    let tls = if port == 465 { Tls::Wrapper(tls_params) } else { Tls::Opportunistic(tls_params) };
    let transport = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(host)
        .port(port)
        .tls(tls)
        .credentials(Credentials::new(user, pass))
        .timeout(Some(Duration::from_secs(15)))
        .build();
    transport.send(email).await.map(|_| ()).map_err(|e| e.to_string())
}

pub fn escape_html(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn smtp_env(from: Option<&str>) -> EmailEnv {
        EmailEnv {
            smtp_user: Some("toko@gmail.com".into()),
            smtp_pass: Some("abcd efgh ijkl mnop".into()),
            email_from: from.map(str::to_string),
            ..Default::default()
        }
    }

    #[test]
    fn gmail_account_is_from_and_display_name_kept() {
        assert_eq!(smtp_env(Some("Ling Studio")).resolve_from_address(), "\"Ling Studio\" <toko@gmail.com>");
        assert_eq!(
            smtp_env(Some("Ling Studio <halo@domainlain.com>")).resolve_from_address(),
            "\"Ling Studio\" <toko@gmail.com>"
        );
        assert_eq!(smtp_env(Some("\"Ling\" <a@b.c>")).resolve_from_address(), "\"Ling\" <toko@gmail.com>");
        assert_eq!(smtp_env(Some("halo@domainlain.com")).resolve_from_address(), "toko@gmail.com");
        assert_eq!(smtp_env(None).resolve_from_address(), "toko@gmail.com");
        assert!(smtp_env(None).configured());
        assert_eq!(smtp_env(None).smtp_port_num(), 465);
        // The resolved From must be parseable by lettre
        assert!(smtp_env(Some("Ling Studio")).resolve_from_address().parse::<Mailbox>().is_ok());
    }

    #[test]
    fn falls_back_to_resend_from() {
        let env = EmailEnv {
            resend_api_key: Some("re_live_key".into()),
            email_from: Some("Ling <halo@domainku.com>".into()),
            ..Default::default()
        };
        assert_eq!(env.resolve_from_address(), "Ling <halo@domainku.com>");
        assert!(env.configured());
        assert!(!env.smtp_configured());
    }

    #[test]
    fn unconfigured_when_nothing_set() {
        assert!(!EmailEnv::default().configured());
        let placeholder = EmailEnv { smtp_user: Some("xxxx@gmail.com".into()), smtp_pass: Some("p".into()), ..Default::default() };
        assert!(!placeholder.configured());
    }

    #[test]
    fn escapes_html() {
        assert_eq!(escape_html("<a href=\"x\">Tom & Jerry's</a>"), "&lt;a href=&quot;x&quot;&gt;Tom &amp; Jerry&#39;s&lt;/a&gt;");
    }
}
