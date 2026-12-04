//! Server-only lookup of the private Drive ids behind an ebook (port of `src/lib/ebook-files.ts`),
//! cached per warm instance so the reader's Range requests and cover hits don't each cost a
//! database round-trip.

use std::time::Duration;

use serde_json::Value;

use crate::error::ApiResult;
use crate::state::SharedState;
use crate::supabase::Key;

const FILES_TTL: Duration = Duration::from_secs(5 * 60);

#[derive(Debug, Clone)]
pub struct EbookFiles {
    pub title: String,
    pub drive_file_id: String,
    pub cover_drive_file_id: Option<String>,
    pub mime_type: String,
    pub status: String,
}

fn cache_key(ebook_id: &str) -> String {
    format!("ebookfiles:{ebook_id}")
}

fn from_row(row: &Value) -> Option<EbookFiles> {
    let s = |k: &str| row.get(k).and_then(Value::as_str).map(str::to_string);
    Some(EbookFiles {
        title: s("title").unwrap_or_else(|| "ebook".to_string()),
        drive_file_id: s("drive_file_id")?,
        cover_drive_file_id: s("cover_drive_file_id"),
        mime_type: s("mime_type").unwrap_or_default(),
        status: s("status").unwrap_or_default(),
    })
}

/// `Ok(None)` when the ebook does not exist (or Supabase is not configured).
pub async fn get_ebook_files(state: &SharedState, ebook_id: &str) -> ApiResult<Option<EbookFiles>> {
    let key = cache_key(ebook_id);
    if let Some(hit) = state.cache.get(&key) {
        return Ok(from_row(&hit));
    }
    let Some(db) = state.supa.as_ref() else {
        return Ok(None);
    };
    let row = db
        .from("ebooks", Key::Service)
        .select("title, drive_file_id, cover_drive_file_id, mime_type, status")
        .eq("id", ebook_id)
        .maybe_single()
        .fetch()
        .await?;
    state.cache.set(key, row.clone(), FILES_TTL);
    Ok(from_row(&row))
}

/// Drop the cached ids after an admin edit/delete.
pub fn forget_ebook_files(state: &SharedState, ebook_id: &str) {
    state.cache.invalidate_prefix(&cache_key(ebook_id));
}
