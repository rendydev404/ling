use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use reqwest::Client;
use serde_json::Value;

use crate::config::Config;
use crate::error::{ApiError, ApiResult};
use crate::supabase::Supabase;

pub type SharedState = Arc<AppState>;

pub struct AppState {
    pub cfg: Config,
    /// None when Supabase env vars are missing ("demo mode").
    pub supa: Option<Supabase>,
    pub http: Client,
    pub cache: TtlCache,
}

impl AppState {
    pub fn from_env() -> Self {
        let cfg = Config::from_env();
        let http = Client::builder()
            .pool_idle_timeout(Duration::from_secs(55))
            .tcp_keepalive(Duration::from_secs(30))
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(20))
            .user_agent("ling-api/1.0")
            .build()
            .expect("http client");
        let supa = match (&cfg.supabase_url, &cfg.supabase_anon_key) {
            (Some(url), Some(anon)) => {
                Some(Supabase::new(http.clone(), url.clone(), anon.clone(), cfg.supabase_service_key.clone()))
            }
            _ => None,
        };
        Self { cfg, supa, http, cache: TtlCache::default() }
    }

    /// The Supabase client, or 503 when it is not configured.
    pub fn db(&self) -> ApiResult<&Supabase> {
        self.supa.as_ref().ok_or_else(|| ApiError::unavailable("Supabase belum dikonfigurasi"))
    }
}

/// Small per-instance TTL cache. Warm Vercel instances reuse it across requests; it is a
/// latency optimisation only — correctness never depends on it.
#[derive(Default)]
pub struct TtlCache {
    inner: Mutex<HashMap<String, (Instant, Value)>>,
}

impl TtlCache {
    pub fn get(&self, key: &str) -> Option<Value> {
        let map = self.inner.lock().ok()?;
        map.get(key).filter(|(exp, _)| *exp > Instant::now()).map(|(_, v)| v.clone())
    }

    pub fn set(&self, key: impl Into<String>, value: Value, ttl: Duration) {
        if let Ok(mut map) = self.inner.lock() {
            if map.len() > 500 {
                let now = Instant::now();
                map.retain(|_, (exp, _)| *exp > now);
                if map.len() > 500 {
                    map.clear();
                }
            }
            map.insert(key.into(), (Instant::now() + ttl, value));
        }
    }

    /// Drops every key starting with `prefix` (e.g. after an admin edit).
    pub fn invalidate_prefix(&self, prefix: &str) {
        if let Ok(mut map) = self.inner.lock() {
            map.retain(|k, _| !k.starts_with(prefix));
        }
    }
}
