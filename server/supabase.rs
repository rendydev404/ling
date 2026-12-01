//! Minimal Supabase client: PostgREST queries, RPC, Storage and Auth over HTTPS.
//!
//! ```ignore
//! let rows = supa.from("products", Key::Service)
//!     .select("id, slug")
//!     .eq("status", "published")
//!     .order("created_at.desc")
//!     .limit(100)
//!     .fetch().await?;
//! ```

use axum::http::StatusCode;
use reqwest::{Client, Method, RequestBuilder};
use serde::Deserialize;
use serde_json::Value;

use crate::error::ApiError;

/// Which credentials a request runs with.
#[derive(Clone, Debug)]
pub enum Key {
    /// Bypasses RLS. Server-only.
    Service,
    /// Anonymous public access (RLS applies).
    Anon,
    /// A signed-in user's access token (RLS applies as that user).
    User(String),
}

/// A PostgREST error, e.g. `{ code: "23503", message: "..." }`.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct PgError {
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub message: String,
    #[serde(skip)]
    pub status: u16,
}

impl PgError {
    pub fn is(&self, code: &str) -> bool {
        self.code.as_deref() == Some(code)
    }
}

impl std::fmt::Display for PgError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl From<PgError> for ApiError {
    fn from(e: PgError) -> Self {
        ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, e.message)
    }
}

pub type PgResult<T> = Result<T, PgError>;

#[derive(Clone)]
pub struct Supabase {
    pub http: Client,
    pub url: String,
    anon_key: String,
    service_key: Option<String>,
}

impl Supabase {
    pub fn new(http: Client, url: String, anon_key: String, service_key: Option<String>) -> Self {
        Self { http, url, anon_key, service_key }
    }

    pub fn has_service_key(&self) -> bool {
        self.service_key.is_some()
    }

    /// Falls back to the user's/anon key when no service key is configured, like the Next app.
    fn bearer(&self, key: &Key) -> String {
        match key {
            Key::Service => self.service_key.clone().unwrap_or_else(|| self.anon_key.clone()),
            Key::Anon => self.anon_key.clone(),
            Key::User(t) => t.clone(),
        }
    }

    fn api_key(&self, key: &Key) -> &str {
        match key {
            Key::Service => self.service_key.as_deref().unwrap_or(&self.anon_key),
            _ => &self.anon_key,
        }
    }

    pub fn request(&self, method: Method, path: &str, key: &Key) -> RequestBuilder {
        self.http
            .request(method, format!("{}{}", self.url, path))
            .header("apikey", self.api_key(key))
            .bearer_auth(self.bearer(key))
    }

    pub fn from(&self, table: &str, key: Key) -> Query {
        Query::new(self.clone(), table.to_string(), key)
    }

    /// Calls a Postgres function: `POST /rest/v1/rpc/{name}`.
    pub async fn rpc(&self, name: &str, args: Value, key: Key) -> PgResult<Value> {
        let res = self
            .request(Method::POST, &format!("/rest/v1/rpc/{name}"), &key)
            .json(&args)
            .send()
            .await
            .map_err(net_err)?;
        read_json(res).await
    }

    /// Returns the user for an access token, or None when the token is invalid/expired.
    pub async fn get_user(&self, token: &str) -> Option<Value> {
        let res = self
            .http
            .get(format!("{}/auth/v1/user", self.url))
            .header("apikey", &self.anon_key)
            .bearer_auth(token)
            .send()
            .await
            .ok()?;
        if !res.status().is_success() {
            return None;
        }
        res.json::<Value>().await.ok()
    }

    /// Upload bytes to Storage. `upsert=false` fails on an existing path.
    pub async fn storage_upload(
        &self,
        bucket: &str,
        path: &str,
        bytes: Vec<u8>,
        content_type: &str,
        cache_control: &str,
    ) -> PgResult<()> {
        let res = self
            .request(Method::POST, &format!("/storage/v1/object/{bucket}/{path}"), &Key::Service)
            .header("content-type", content_type)
            .header("cache-control", cache_control)
            .header("x-upsert", "false")
            .body(bytes)
            .send()
            .await
            .map_err(net_err)?;
        read_json(res).await.map(|_| ())
    }

    pub async fn storage_create_bucket(&self, id: &str, public: bool, allowed_mime: &[&str]) -> PgResult<()> {
        let res = self
            .request(Method::POST, "/storage/v1/bucket", &Key::Service)
            .json(&serde_json::json!({ "id": id, "name": id, "public": public, "allowed_mime_types": allowed_mime }))
            .send()
            .await
            .map_err(net_err)?;
        read_json(res).await.map(|_| ())
    }

    pub async fn storage_remove(&self, bucket: &str, paths: &[String]) -> PgResult<()> {
        let res = self
            .request(Method::DELETE, &format!("/storage/v1/object/{bucket}"), &Key::Service)
            .json(&serde_json::json!({ "prefixes": paths }))
            .send()
            .await
            .map_err(net_err)?;
        read_json(res).await.map(|_| ())
    }

    /// Signed URL for a private object (absolute URL).
    pub async fn storage_signed_url(&self, bucket: &str, path: &str, expires_in: u64, download: bool) -> PgResult<String> {
        let res = self
            .request(Method::POST, &format!("/storage/v1/object/sign/{bucket}/{path}"), &Key::Service)
            .json(&serde_json::json!({ "expiresIn": expires_in }))
            .send()
            .await
            .map_err(net_err)?;
        let v = read_json(res).await?;
        let signed = v
            .get("signedURL")
            .or_else(|| v.get("signedUrl"))
            .and_then(Value::as_str)
            .ok_or_else(|| PgError { message: "Signed URL tidak tersedia".into(), ..Default::default() })?;
        let mut url = format!("{}/storage/v1{}", self.url, signed);
        if download {
            url.push_str(if url.contains('?') { "&download=" } else { "?download=" });
        }
        Ok(url)
    }

    pub fn public_object_url(&self, bucket: &str, path: &str) -> String {
        format!("{}/storage/v1/object/public/{bucket}/{path}", self.url)
    }
}

fn net_err(e: reqwest::Error) -> PgError {
    PgError { code: None, message: format!("Supabase tidak dapat dihubungi: {e}"), status: 502 }
}

async fn read_json(res: reqwest::Response) -> PgResult<Value> {
    let status = res.status();
    let text = res.text().await.map_err(net_err)?;
    if status.is_success() {
        if text.trim().is_empty() {
            return Ok(Value::Null);
        }
        return serde_json::from_str(&text).map_err(|e| PgError { message: e.to_string(), status: 500, ..Default::default() });
    }
    let mut err: PgError = serde_json::from_str(&text).unwrap_or_else(|_| PgError { message: text.clone(), ..Default::default() });
    if err.message.is_empty() {
        err.message = format!("Supabase error {status}");
    }
    // Storage uses `error`/`statusCode` instead of `code`/`message`.
    if err.code.is_none()
        && let Ok(v) = serde_json::from_str::<Value>(&text)
    {
        err.code = v.get("statusCode").and_then(|c| c.as_str().map(String::from).or_else(|| Some(c.to_string())));
        if let Some(m) = v.get("error").and_then(Value::as_str)
            && err.message.starts_with('{')
        {
            err.message = m.to_string();
        }
    }
    err.status = status.as_u16();
    Err(err)
}

/// PostgREST filter value encoding (commas/parens need quoting inside `in.(...)`).
fn quote_list_item(v: &str) -> String {
    if v.contains([',', '(', ')', '"', ' ']) {
        format!("\"{}\"", v.replace('"', "\\\""))
    } else {
        v.to_string()
    }
}

pub struct Query {
    supa: Supabase,
    table: String,
    key: Key,
    params: Vec<(String, String)>,
    prefer: Vec<&'static str>,
    single: bool,
    maybe_single: bool,
    count: bool,
}

impl Query {
    fn new(supa: Supabase, table: String, key: Key) -> Self {
        Self { supa, table, key, params: vec![], prefer: vec![], single: false, maybe_single: false, count: false }
    }

    fn push(mut self, k: impl Into<String>, v: impl Into<String>) -> Self {
        self.params.push((k.into(), v.into()));
        self
    }

    pub fn select(self, cols: &str) -> Self {
        let compact: String = cols.split_whitespace().collect::<Vec<_>>().join("");
        self.push("select", compact)
    }
    pub fn eq(self, col: &str, v: impl ToString) -> Self {
        self.push(col, format!("eq.{}", v.to_string()))
    }
    pub fn neq(self, col: &str, v: impl ToString) -> Self {
        self.push(col, format!("neq.{}", v.to_string()))
    }
    pub fn gt(self, col: &str, v: impl ToString) -> Self {
        self.push(col, format!("gt.{}", v.to_string()))
    }
    pub fn gte(self, col: &str, v: impl ToString) -> Self {
        self.push(col, format!("gte.{}", v.to_string()))
    }
    pub fn lt(self, col: &str, v: impl ToString) -> Self {
        self.push(col, format!("lt.{}", v.to_string()))
    }
    pub fn lte(self, col: &str, v: impl ToString) -> Self {
        self.push(col, format!("lte.{}", v.to_string()))
    }
    /// Case-insensitive exact match: `ilike` with LIKE wildcards escaped.
    pub fn ieq(self, col: &str, v: &str) -> Self {
        let escaped = v.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
        self.push(col, format!("ilike.{escaped}"))
    }
    pub fn is_null(self, col: &str) -> Self {
        self.push(col, "is.null")
    }
    pub fn not_null(self, col: &str) -> Self {
        self.push(col, "not.is.null")
    }
    pub fn in_list<S: AsRef<str>>(self, col: &str, values: &[S]) -> Self {
        let list = values.iter().map(|v| quote_list_item(v.as_ref())).collect::<Vec<_>>().join(",");
        self.push(col, format!("in.({list})"))
    }
    /// `cs` (array contains), e.g. `events` contains `{order.paid}`.
    pub fn contains(self, col: &str, values: &[&str]) -> Self {
        self.push(col, format!("cs.{{{}}}", values.join(",")))
    }
    /// Raw filter, e.g. `filter("or", "(a.eq.1,b.eq.2)")`.
    pub fn filter(self, col: &str, expr: &str) -> Self {
        self.push(col, expr.to_string())
    }
    /// `order("created_at.desc")`; call repeatedly for multiple keys.
    pub fn order(mut self, spec: &str) -> Self {
        if let Some(existing) = self.params.iter_mut().find(|(k, _)| k == "order") {
            existing.1.push(',');
            existing.1.push_str(spec);
            return self;
        }
        self.push("order", spec)
    }
    pub fn limit(self, n: usize) -> Self {
        self.push("limit", n.to_string())
    }
    pub fn single(mut self) -> Self {
        self.single = true;
        self
    }
    /// Like `single()` but returns `Value::Null` instead of an error when no row matches.
    pub fn maybe_single(mut self) -> Self {
        self.maybe_single = true;
        self
    }
    /// Ask for `count=exact`; read it with `fetch_count`.
    pub fn count_exact(mut self) -> Self {
        self.count = true;
        self
    }

    fn build(&self, method: Method) -> RequestBuilder {
        let mut req = self
            .supa
            .request(method, &format!("/rest/v1/{}", self.table), &self.key)
            .query(&self.params);
        let mut prefer: Vec<&str> = self.prefer.clone();
        if self.count {
            prefer.push("count=exact");
        }
        if !prefer.is_empty() {
            req = req.header("Prefer", prefer.join(","));
        }
        if self.single {
            req = req.header("Accept", "application/vnd.pgrst.object+json");
        }
        req
    }

    /// GET. Returns an array, or an object with `single()`, or Null with `maybe_single()` and no row.
    pub async fn fetch(self) -> PgResult<Value> {
        let res = self.build(Method::GET).send().await.map_err(net_err)?;
        let v = read_json(res).await?;
        if self.maybe_single {
            return Ok(match v {
                Value::Array(mut rows) if !rows.is_empty() => rows.swap_remove(0),
                Value::Array(_) => Value::Null,
                other => other,
            });
        }
        Ok(v)
    }

    /// GET returning rows, defaulting to an empty list.
    pub async fn rows(self) -> PgResult<Vec<Value>> {
        Ok(match self.fetch().await? {
            Value::Array(rows) => rows,
            Value::Null => vec![],
            other => vec![other],
        })
    }

    /// HEAD with `count=exact`; returns the total row count.
    pub async fn fetch_count(mut self) -> PgResult<u64> {
        self.count = true;
        let res = self.build(Method::HEAD).send().await.map_err(net_err)?;
        let status = res.status();
        let range = res.headers().get("content-range").and_then(|h| h.to_str().ok()).unwrap_or("").to_string();
        if !status.is_success() {
            return Err(PgError { message: format!("Count gagal ({status})"), status: status.as_u16(), ..Default::default() });
        }
        Ok(range.rsplit('/').next().and_then(|n| n.parse().ok()).unwrap_or(0))
    }

    /// INSERT; returns inserted rows when `select()` was called.
    pub async fn insert(mut self, body: Value) -> PgResult<Value> {
        self.prefer.push(if self.params.iter().any(|(k, _)| k == "select") { "return=representation" } else { "return=minimal" });
        let res = self.build(Method::POST).json(&body).send().await.map_err(net_err)?;
        read_json(res).await
    }

    /// UPSERT on the given conflict columns.
    pub async fn upsert(mut self, body: Value, on_conflict: &str, ignore_duplicates: bool) -> PgResult<Value> {
        self.prefer.push(if ignore_duplicates { "resolution=ignore-duplicates" } else { "resolution=merge-duplicates" });
        self.prefer.push(if self.params.iter().any(|(k, _)| k == "select") { "return=representation" } else { "return=minimal" });
        let res = self
            .build(Method::POST)
            .query(&[("on_conflict", on_conflict)])
            .json(&body)
            .send()
            .await
            .map_err(net_err)?;
        read_json(res).await
    }

    /// UPDATE matching rows; always returns the updated rows (use to detect compare-and-set misses).
    pub async fn update(mut self, body: Value) -> PgResult<Vec<Value>> {
        self.prefer.push("return=representation");
        if !self.params.iter().any(|(k, _)| k == "select") {
            self.params.push(("select".into(), "id".into()));
        }
        let res = self.build(Method::PATCH).json(&body).send().await.map_err(net_err)?;
        Ok(match read_json(res).await? {
            Value::Array(rows) => rows,
            Value::Null => vec![],
            other => vec![other],
        })
    }

    pub async fn delete(mut self) -> PgResult<()> {
        self.prefer.push("return=minimal");
        let res = self.build(Method::DELETE).send().await.map_err(net_err)?;
        read_json(res).await.map(|_| ())
    }
}
