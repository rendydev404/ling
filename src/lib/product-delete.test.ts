import { describe, expect, it } from "vitest";
import type { SupabaseClient } from "@supabase/supabase-js";
import { archivedSlug, deleteProduct } from "./product-delete";

type Err = { code?: string; message: string } | null;

function fakeClient(opts: {
  product: Record<string, unknown> | null;
  deleteError?: Err;
  updateError?: Err;
}) {
  const calls: { op: string; payload?: unknown; id?: unknown }[] = [];
  const client = {
    from() {
      return {
        select: () => ({
          eq: () => ({ maybeSingle: async () => ({ data: opts.product, error: null }) }),
        }),
        delete: () => ({
          eq: async (_col: string, id: unknown) => {
            calls.push({ op: "delete", id });
            return { error: opts.deleteError ?? null };
          },
        }),
        update: (payload: unknown) => ({
          eq: async (_col: string, id: unknown) => {
            calls.push({ op: "update", payload, id });
            return { error: opts.updateError ?? null };
          },
        }),
      };
    },
  };
  return { client: client as unknown as SupabaseClient, calls };
}

const ID = "6f1c2a9e-1b2c-4d5e-8f90-123456789abc";
const PRODUCT = { id: ID, slug: "ebook-keuangan", metadata: { foo: 1 } };

describe("deleteProduct", () => {
  it("hard-deletes a product without order history", async () => {
    const { client, calls } = fakeClient({ product: PRODUCT });
    expect(await deleteProduct(client, ID)).toEqual({ ok: true, mode: "deleted", slug: "ebook-keuangan" });
    expect(calls.map((c) => c.op)).toEqual(["delete"]);
  });

  it("archives a product still referenced by orders (FK violation)", async () => {
    const { client, calls } = fakeClient({
      product: PRODUCT,
      deleteError: { code: "23503", message: "violates foreign key constraint order_items_product_id_fkey" },
    });
    expect(await deleteProduct(client, ID)).toEqual({ ok: true, mode: "archived", slug: "ebook-keuangan" });
    const update = calls.find((c) => c.op === "update")!.payload as Record<string, unknown>;
    expect(update.status).toBe("archived");
    expect(update.is_featured).toBe(false);
    expect(update.slug).toBe("ebook-keuangan-dihapus-6f1c2a9e");
    expect(update.metadata).toMatchObject({ foo: 1, deleted_at: expect.any(String) });
  });

  it("returns 404 when the product does not exist", async () => {
    const { client, calls } = fakeClient({ product: null });
    expect(await deleteProduct(client, ID)).toEqual({ ok: false, status: 404, error: "Produk tidak ditemukan" });
    expect(calls).toEqual([]);
  });

  it("surfaces other database errors", async () => {
    const { client } = fakeClient({ product: PRODUCT, deleteError: { code: "42501", message: "permission denied" } });
    expect(await deleteProduct(client, ID)).toEqual({ ok: false, status: 500, error: "permission denied" });
  });
});

describe("archivedSlug", () => {
  it("stays within the 180-char slug limit", () => {
    const slug = archivedSlug("a".repeat(180), ID);
    expect(slug.length).toBe(180);
    expect(slug.endsWith("-dihapus-6f1c2a9e")).toBe(true);
  });
});
