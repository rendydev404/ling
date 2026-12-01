//! Product deletion (port of `src/lib/product-delete.ts`). Products with order history cannot
//! be hard-deleted (`order_items.product_id` is ON DELETE RESTRICT and order records must stay),
//! so those are soft-deleted: archived, slug freed, hidden from the admin list via
//! `metadata.deleted_at`.

use std::future::Future;

use serde_json::{Map, Value, json};

use crate::supabase::{Key, PgError, Supabase};

/// Postgres foreign_key_violation: the product is still referenced (e.g. by order_items).
const FK_VIOLATION: &str = "23503";
const SLUG_MAX: usize = 180;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeleteMode {
    Deleted,
    Archived,
}

impl DeleteMode {
    pub fn as_str(self) -> &'static str {
        match self {
            DeleteMode::Deleted => "deleted",
            DeleteMode::Archived => "archived",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeleteResult {
    Ok { mode: DeleteMode, slug: String },
    Err { status: u16, error: String },
}

/// The three product-table operations `delete_product` needs (fakeable in tests).
pub trait ProductStore {
    /// `select id, slug, metadata where id = ?` (None when missing).
    fn find(&self, id: &str) -> impl Future<Output = Result<Option<Value>, PgError>> + Send;
    fn delete(&self, id: &str) -> impl Future<Output = Result<(), PgError>> + Send;
    fn update(&self, id: &str, payload: Value) -> impl Future<Output = Result<(), PgError>> + Send;
}

/// Service-role Supabase implementation.
pub struct SupabaseProducts<'a>(pub &'a Supabase);

impl ProductStore for SupabaseProducts<'_> {
    async fn find(&self, id: &str) -> Result<Option<Value>, PgError> {
        let row = self
            .0
            .from("products", Key::Service)
            .select("id, slug, metadata")
            .eq("id", id)
            .maybe_single()
            .fetch()
            .await?;
        Ok((!row.is_null()).then_some(row))
    }
    async fn delete(&self, id: &str) -> Result<(), PgError> {
        self.0
            .from("products", Key::Service)
            .eq("id", id)
            .delete()
            .await
    }
    async fn update(&self, id: &str, payload: Value) -> Result<(), PgError> {
        self.0
            .from("products", Key::Service)
            .eq("id", id)
            .update(payload)
            .await
            .map(|_| ())
    }
}

/// Slug for a soft-deleted product: frees the original slug for reuse and kills the old URL,
/// kept within the `products.slug` length limit.
pub fn archived_slug(slug: &str, id: &str) -> String {
    let id8: String = id.chars().filter(|c| *c != '-').take(8).collect();
    let suffix = format!("-dihapus-{id8}");
    let keep = SLUG_MAX.saturating_sub(suffix.chars().count());
    let head: String = slug.chars().take(keep).collect();
    format!("{head}{suffix}")
}

fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

pub async fn delete_product<S: ProductStore>(store: &S, id: &str) -> DeleteResult {
    let product = match store.find(id).await {
        Err(e) => {
            return DeleteResult::Err {
                status: 500,
                error: e.message,
            };
        }
        Ok(None) => {
            return DeleteResult::Err {
                status: 404,
                error: "Produk tidak ditemukan".into(),
            };
        }
        Ok(Some(p)) => p,
    };
    let slug = product
        .get("slug")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();

    let delete_error = match store.delete(id).await {
        Ok(()) => {
            return DeleteResult::Ok {
                mode: DeleteMode::Deleted,
                slug,
            };
        }
        Err(e) => e,
    };
    if !delete_error.is(FK_VIOLATION) {
        return DeleteResult::Err {
            status: 500,
            error: delete_error.message,
        };
    }

    let product_id = product.get("id").and_then(Value::as_str).unwrap_or(id);
    let mut metadata = match product.get("metadata") {
        Some(Value::Object(m)) => m.clone(),
        _ => Map::new(),
    };
    let now = now_iso();
    metadata.insert("deleted_at".into(), Value::String(now.clone()));
    let payload = json!({
        "status": "archived",
        "is_featured": false,
        "slug": archived_slug(&slug, product_id),
        "metadata": metadata,
        "updated_at": now,
    });
    match store.update(id, payload).await {
        Ok(()) => DeleteResult::Ok {
            mode: DeleteMode::Archived,
            slug,
        },
        Err(e) => DeleteResult::Err {
            status: 500,
            error: e.message,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    const ID: &str = "6f1c2a9e-1b2c-4d5e-8f90-123456789abc";

    struct Fake {
        product: Option<Value>,
        delete_error: Option<PgError>,
        update_error: Option<PgError>,
        calls: Mutex<Vec<(String, Option<Value>)>>,
    }

    fn pg(code: &str, message: &str) -> PgError {
        PgError {
            code: Some(code.into()),
            message: message.into(),
            status: 409,
        }
    }

    fn fake(product: Option<Value>, delete_error: Option<PgError>) -> Fake {
        Fake {
            product,
            delete_error,
            update_error: None,
            calls: Mutex::new(vec![]),
        }
    }

    fn product() -> Value {
        json!({ "id": ID, "slug": "ebook-keuangan", "metadata": { "foo": 1 } })
    }

    impl ProductStore for Fake {
        async fn find(&self, _id: &str) -> Result<Option<Value>, PgError> {
            Ok(self.product.clone())
        }
        async fn delete(&self, _id: &str) -> Result<(), PgError> {
            self.calls.lock().unwrap().push(("delete".into(), None));
            self.delete_error.clone().map_or(Ok(()), Err)
        }
        async fn update(&self, _id: &str, payload: Value) -> Result<(), PgError> {
            self.calls
                .lock()
                .unwrap()
                .push(("update".into(), Some(payload)));
            self.update_error.clone().map_or(Ok(()), Err)
        }
    }

    fn ops(f: &Fake) -> Vec<String> {
        f.calls
            .lock()
            .unwrap()
            .iter()
            .map(|(op, _)| op.clone())
            .collect()
    }

    #[tokio::test]
    async fn hard_deletes_a_product_without_order_history() {
        let f = fake(Some(product()), None);
        assert_eq!(
            delete_product(&f, ID).await,
            DeleteResult::Ok {
                mode: DeleteMode::Deleted,
                slug: "ebook-keuangan".into()
            }
        );
        assert_eq!(ops(&f), vec!["delete"]);
    }

    #[tokio::test]
    async fn archives_a_product_still_referenced_by_orders() {
        let f = fake(
            Some(product()),
            Some(pg(
                "23503",
                "violates foreign key constraint order_items_product_id_fkey",
            )),
        );
        assert_eq!(
            delete_product(&f, ID).await,
            DeleteResult::Ok {
                mode: DeleteMode::Archived,
                slug: "ebook-keuangan".into()
            }
        );
        let calls = f.calls.lock().unwrap();
        let update = calls
            .iter()
            .find(|(op, _)| op == "update")
            .and_then(|(_, p)| p.clone())
            .unwrap();
        assert_eq!(update["status"], "archived");
        assert_eq!(update["is_featured"], false);
        assert_eq!(update["slug"], "ebook-keuangan-dihapus-6f1c2a9e");
        assert_eq!(update["metadata"]["foo"], 1);
        assert!(update["metadata"]["deleted_at"].is_string());
    }

    #[tokio::test]
    async fn returns_404_when_the_product_does_not_exist() {
        let f = fake(None, None);
        assert_eq!(
            delete_product(&f, ID).await,
            DeleteResult::Err {
                status: 404,
                error: "Produk tidak ditemukan".into()
            }
        );
        assert!(ops(&f).is_empty());
    }

    #[tokio::test]
    async fn surfaces_other_database_errors() {
        let f = fake(Some(product()), Some(pg("42501", "permission denied")));
        assert_eq!(
            delete_product(&f, ID).await,
            DeleteResult::Err {
                status: 500,
                error: "permission denied".into()
            }
        );
    }

    #[tokio::test]
    async fn surfaces_archive_errors() {
        let mut f = fake(Some(product()), Some(pg("23503", "fk")));
        f.update_error = Some(pg("XX000", "boom"));
        assert_eq!(
            delete_product(&f, ID).await,
            DeleteResult::Err {
                status: 500,
                error: "boom".into()
            }
        );
    }

    #[test]
    fn archived_slug_stays_within_the_180_char_limit() {
        let slug = archived_slug(&"a".repeat(180), ID);
        assert_eq!(slug.len(), 180);
        assert!(slug.ends_with("-dihapus-6f1c2a9e"));
    }
}
