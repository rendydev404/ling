//! Environment configuration. Reads the same variable names the Next.js app used, so the
//! existing Vercel environment keeps working unchanged.

use std::env;

/// Values containing these markers are template placeholders and count as unset.
fn is_placeholder(v: &str) -> bool {
    v.contains("xxxx") || v.contains("your-project-ref") || v.trim().is_empty()
}

pub fn var(name: &str) -> Option<String> {
    env::var(name).ok().filter(|v| !is_placeholder(v))
}

pub fn var_or(name: &str, default: &str) -> String {
    var(name).unwrap_or_else(|| default.to_string())
}

/// The store owner. Mirrors `PRIMARY_ADMIN_EMAIL` in the SQL `is_admin()` function.
pub const PRIMARY_ADMIN_EMAIL: &str = "rendyakun50@gmail.com";

pub fn is_primary_admin_email(email: &str) -> bool {
    email.trim().eq_ignore_ascii_case(PRIMARY_ADMIN_EMAIL)
}

#[derive(Clone, Debug)]
pub struct Config {
    pub supabase_url: Option<String>,
    pub supabase_anon_key: Option<String>,
    pub supabase_service_key: Option<String>,
    pub app_url: String,
    pub cron_secret: Option<String>,
}

impl Config {
    pub fn from_env() -> Self {
        let app_url = var("NEXT_PUBLIC_APP_URL")
            .or_else(|| var("VERCEL_PROJECT_PRODUCTION_URL").map(|h| format!("https://{h}")))
            .unwrap_or_else(|| "http://localhost:5173".to_string());
        Self {
            supabase_url: var("NEXT_PUBLIC_SUPABASE_URL").map(|u| u.trim_end_matches('/').to_string()),
            supabase_anon_key: var("NEXT_PUBLIC_SUPABASE_ANON_KEY"),
            supabase_service_key: var("SUPABASE_SERVICE_ROLE_KEY"),
            app_url: app_url.trim_end_matches('/').to_string(),
            cron_secret: var("CRON_SECRET"),
        }
    }

    pub fn supabase_configured(&self) -> bool {
        self.supabase_url.is_some() && self.supabase_anon_key.is_some()
    }
}
