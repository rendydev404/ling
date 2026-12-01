//! Ling storefront API (Rust). Served as a single Vercel Function (`api/index.rs`);
//! runs as a plain HTTP server for local development.

pub mod auth;
pub mod checkout_engine;
pub mod config;
pub mod drive;
pub mod ebook_files;
pub mod email;
pub mod error;
pub mod fulfillment;
pub mod http;
pub mod member_data;
pub mod midtrans;
pub mod order_access;
pub mod order_token;
pub mod payment_channels;
pub mod payment_methods;
pub mod product_delete;
pub mod reader_token;
pub mod routes;
pub mod state;
pub mod storefront;
pub mod supabase;
pub mod utils;
pub mod webhooks_out;

use std::sync::{Arc, OnceLock};

use state::{AppState, SharedState};

/// One state per warm instance so HTTP connections and caches are reused across requests.
pub fn shared_state() -> SharedState {
    static STATE: OnceLock<SharedState> = OnceLock::new();
    STATE.get_or_init(|| Arc::new(AppState::from_env())).clone()
}

pub fn app() -> axum::Router {
    routes::router(shared_state())
}
