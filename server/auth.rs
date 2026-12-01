//! Request authentication. The SPA sends the Supabase access token as
//! `Authorization: Bearer <token>`; we validate it with Supabase Auth (`/auth/v1/user`)
//! and cache the result briefly per warm instance.

use std::time::Duration;

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use serde_json::{Value, json};

use crate::config::is_primary_admin_email;
use crate::error::ApiError;
use crate::state::SharedState;
use crate::supabase::Key;

#[derive(Clone, Debug)]
pub struct AuthUser {
    pub id: String,
    pub email: String,
    pub token: String,
    /// Raw `auth.users` JSON (user_metadata, created_at, ...).
    pub raw: Value,
}

impl AuthUser {
    pub fn key(&self) -> Key {
        Key::User(self.token.clone())
    }
}

pub fn bearer_token(parts: &Parts) -> Option<String> {
    let h = parts.headers.get("authorization")?.to_str().ok()?;
    let t = h.strip_prefix("Bearer ").or_else(|| h.strip_prefix("bearer "))?.trim();
    (!t.is_empty()).then(|| t.to_string())
}

pub async fn resolve_user(state: &SharedState, token: &str) -> Option<AuthUser> {
    let cache_key = format!("auth:{}", &token[token.len().saturating_sub(48)..]);
    let raw = match state.cache.get(&cache_key) {
        Some(v) => v,
        None => {
            let v = state.supa.as_ref()?.get_user(token).await?;
            state.cache.set(cache_key, v.clone(), Duration::from_secs(60));
            v
        }
    };
    let id = raw.get("id")?.as_str()?.to_string();
    let email = raw.get("email").and_then(Value::as_str).unwrap_or("").to_string();
    Some(AuthUser { id, email, token: token.to_string(), raw })
}

/// Requires a signed-in user (401 otherwise).
impl FromRequestParts<SharedState> for AuthUser {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &SharedState) -> Result<Self, Self::Rejection> {
        let token = bearer_token(parts).ok_or_else(ApiError::unauthorized)?;
        resolve_user(state, &token).await.ok_or_else(ApiError::unauthorized)
    }
}

/// Optional user: never rejects.
pub struct MaybeUser(pub Option<AuthUser>);

impl FromRequestParts<SharedState> for MaybeUser {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &SharedState) -> Result<Self, Self::Rejection> {
        let Some(token) = bearer_token(parts) else { return Ok(MaybeUser(None)) };
        Ok(MaybeUser(resolve_user(state, &token).await))
    }
}

/// Requires an admin: the primary admin email, or `profiles.role = 'admin'`.
/// Admin handlers then use `Key::Service` (same as `assertAdminApi` in the Next app).
pub struct AdminUser(pub AuthUser);

impl FromRequestParts<SharedState> for AdminUser {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &SharedState) -> Result<Self, Self::Rejection> {
        let user = AuthUser::from_request_parts(parts, state).await?;
        if is_primary_admin_email(&user.email) {
            return Ok(AdminUser(user));
        }
        let role_key = format!("role:{}", user.id);
        let role = match state.cache.get(&role_key) {
            Some(v) => v,
            None => {
                let db = state.db()?;
                let row = db
                    .from("profiles", user.key())
                    .select("role")
                    .eq("id", &user.id)
                    .maybe_single()
                    .fetch()
                    .await
                    .unwrap_or(Value::Null);
                let role = row.get("role").cloned().unwrap_or(Value::Null);
                state.cache.set(role_key, role.clone(), Duration::from_secs(60));
                role
            }
        };
        if role.as_str() == Some("admin") { Ok(AdminUser(user)) } else { Err(ApiError::forbidden()) }
    }
}

const PROFILE_COLUMNS: &str =
    "id, email, full_name, phone, avatar_url, role, bank_name, bank_account_number, bank_account_holder, created_at";

/// Port of `getCurrentUserProfile`: the primary admin gets a synthesised profile; other users
/// get their `profiles` row, created on first sight if missing.
pub async fn load_profile(state: &SharedState, user: &AuthUser) -> Value {
    let meta = user.raw.get("user_metadata").cloned().unwrap_or(Value::Null);
    let meta_str = |k: &str| meta.get(k).and_then(Value::as_str).map(str::to_string);
    if is_primary_admin_email(&user.email) {
        return json!({
            "id": user.id,
            "email": user.email,
            "full_name": meta_str("full_name").unwrap_or_else(|| "Rendy (Admin)".into()),
            "phone": meta_str("phone"),
            "avatar_url": null,
            "role": "admin",
            "bank_name": null,
            "bank_account_number": null,
            "bank_account_holder": null,
            "created_at": user.raw.get("created_at").cloned().unwrap_or(Value::Null),
        });
    }
    let Some(db) = state.supa.as_ref() else { return Value::Null };
    let existing = db
        .from("profiles", user.key())
        .select(PROFILE_COLUMNS)
        .eq("id", &user.id)
        .maybe_single()
        .fetch()
        .await;
    match existing {
        Ok(v) if !v.is_null() => v,
        Err(e) if e.is("PGRST205") => Value::Null,
        _ => {
            let full_name = meta_str("full_name")
                .or_else(|| user.email.split('@').next().map(str::to_string))
                .unwrap_or_else(|| "Pengguna".into());
            let row = json!({ "id": user.id, "email": user.email, "full_name": full_name, "phone": meta_str("phone"), "role": "buyer" });
            db.from("profiles", Key::Service)
                .select(PROFILE_COLUMNS)
                .upsert(json!([row]), "id", false)
                .await
                .ok()
                .and_then(|v| v.as_array().and_then(|a| a.first().cloned()))
                .unwrap_or(row)
        }
    }
}

pub fn is_admin_profile(user: &AuthUser, profile: &Value) -> bool {
    is_primary_admin_email(&user.email) || profile.get("role").and_then(Value::as_str) == Some("admin")
}
