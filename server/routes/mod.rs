//! HTTP routes. Each area lives in its own module and exposes `routes()`; this file only
//! composes them so modules can be worked on independently.

use axum::Router;
use axum::routing::get;
use serde_json::json;

use crate::state::SharedState;

pub mod admin;
pub mod affiliate;
pub mod checkout;
pub mod cron;
pub mod ebooks;
pub mod member;
pub mod orders;
pub mod public;

pub fn router(state: SharedState) -> Router {
    let api = Router::new()
        .route("/health", get(|| async { axum::Json(json!({ "ok": true })) }))
        .merge(public::routes())
        .merge(checkout::routes())
        .merge(orders::routes())
        .merge(member::routes())
        .merge(ebooks::routes())
        .merge(affiliate::routes())
        .merge(admin::routes())
        .merge(cron::routes());

    Router::new()
        .nest("/api", api)
        .fallback(|| async { crate::error::ApiError::not_found("Endpoint tidak ditemukan") })
        .with_state(state)
}
