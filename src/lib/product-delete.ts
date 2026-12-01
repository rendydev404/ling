import type { SupabaseClient } from "@supabase/supabase-js";

/** Postgres foreign_key_violation — the product is still referenced (e.g. by order_items). */
const FK_VIOLATION = "23503";
const SLUG_MAX = 180;

export type DeleteProductResult =
  | { ok: true; mode: "deleted" | "archived"; slug: string }
  | { ok: false; status: number; error: string };

/**
 * Slug for a soft-deleted product: frees the original slug for reuse and kills the old URL.
 * Kept within the products.slug length limit.
 */
export function archivedSlug(slug: string, id: string): string {
  const suffix = `-dihapus-${id.replace(/-/g, "").slice(0, 8)}`;
  return `${slug.slice(0, SLUG_MAX - suffix.length)}${suffix}`;
}

/**
 * Deletes a product. Products with order history cannot be hard-deleted
 * (order_items.product_id is ON DELETE RESTRICT, and the order records must stay),
 * so those are soft-deleted instead: archived, slug freed, and hidden from the admin list
 * via metadata.deleted_at.
 */
export async function deleteProduct(
  supabase: SupabaseClient,
  id: string
): Promise<DeleteProductResult> {
  const { data: product, error: findError } = await supabase
    .from("products")
    .select("id, slug, metadata")
    .eq("id", id)
    .maybeSingle();

  if (findError) return { ok: false, status: 500, error: findError.message };
  if (!product) return { ok: false, status: 404, error: "Produk tidak ditemukan" };

  const { error: deleteError } = await supabase.from("products").delete().eq("id", id);
  if (!deleteError) return { ok: true, mode: "deleted", slug: product.slug };

  if (deleteError.code !== FK_VIOLATION) {
    return { ok: false, status: 500, error: deleteError.message };
  }

  const metadata = (product.metadata as Record<string, unknown> | null) ?? {};
  const { error: archiveError } = await supabase
    .from("products")
    .update({
      status: "archived",
      is_featured: false,
      slug: archivedSlug(product.slug, product.id),
      metadata: { ...metadata, deleted_at: new Date().toISOString() },
      updated_at: new Date().toISOString(),
    })
    .eq("id", id);

  if (archiveError) return { ok: false, status: 500, error: archiveError.message };
  return { ok: true, mode: "archived", slug: product.slug };
}
