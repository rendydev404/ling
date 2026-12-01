import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  ApiError,
  __resetCache,
  clearPrivateQueries,
  fetchQuery,
  getQueryState,
  isPrivateKey,
  markStale,
  readJson,
  setQueryData,
  takePrefetch,
  withAccessToken,
} from "./api";

function jsonResponse(body: unknown, status = 200) {
  return new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json" } });
}

describe("readJson", () => {
  it("returns the parsed body for 2xx", async () => {
    await expect(readJson(jsonResponse({ ok: 1 }))).resolves.toEqual({ ok: 1 });
  });

  it("throws ApiError with the server `error` message", async () => {
    const err = (await readJson(jsonResponse({ error: "Produk tidak ditemukan." }, 404)).catch((e: unknown) => e)) as ApiError;
    expect(err).toBeInstanceOf(ApiError);
    expect(err.status).toBe(404);
    expect(err.message).toBe("Produk tidak ditemukan.");
  });

  it("falls back to a friendly message for non-JSON errors", async () => {
    const err = (await readJson(new Response("<html>bad gateway</html>", { status: 502 })).catch((e: unknown) => e)) as ApiError;
    expect(err).toBeInstanceOf(ApiError);
    expect(err.status).toBe(502);
    expect(err.message).toMatch(/502/);
  });
});

describe("query cache", () => {
  const fetchMock = vi.fn();
  beforeEach(() => {
    __resetCache();
    fetchMock.mockReset();
    vi.stubGlobal("fetch", fetchMock);
  });
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("dedupes concurrent requests for the same key", async () => {
    fetchMock.mockResolvedValue(jsonResponse({ n: 1 }));
    const [a, b] = await Promise.all([fetchQuery("/api/storefront"), fetchQuery("/api/storefront")]);
    expect(a).toEqual({ n: 1 });
    expect(b).toEqual({ n: 1 });
    expect(fetchMock).toHaveBeenCalledTimes(1);
    expect(getQueryState("/api/storefront").data).toEqual({ n: 1 });
    expect(getQueryState("/api/storefront").updatedAt).toBeGreaterThan(0);
  });

  it("keeps stale data and records the error when a refetch fails", async () => {
    fetchMock.mockResolvedValueOnce(jsonResponse({ v: 1 }));
    await fetchQuery("/api/storefront");
    fetchMock.mockResolvedValueOnce(jsonResponse({ error: "down" }, 503));
    await expect(fetchQuery("/api/storefront", { force: true })).rejects.toBeInstanceOf(ApiError);
    const state = getQueryState("/api/storefront");
    expect(state.data).toEqual({ v: 1 });
    expect(state.error?.message).toBe("down");
    expect(state.fetching).toBe(false);
  });

  it("maps network failures to a status 0 ApiError", async () => {
    fetchMock.mockRejectedValue(new TypeError("Failed to fetch"));
    const err = (await fetchQuery("/api/storefront").catch((e: unknown) => e)) as ApiError;
    expect(err).toBeInstanceOf(ApiError);
    expect(err.status).toBe(0);
  });

  it("consumes the index.html prefetch promise exactly once", async () => {
    const g = globalThis as unknown as { window?: unknown; __prefetch?: Record<string, Promise<Response>> };
    const hadWindow = "window" in globalThis;
    if (!hadWindow) g.window = globalThis;
    g.__prefetch = { "/api/products/kelas": Promise.resolve(jsonResponse({ product: { slug: "kelas" } })) };
    try {
      expect(takePrefetch("/api/other")).toBeNull();
      const data = await fetchQuery("/api/products/kelas");
      expect(data).toEqual({ product: { slug: "kelas" } });
      expect(fetchMock).not.toHaveBeenCalled();
      expect(g.__prefetch["/api/products/kelas"]).toBeUndefined();
    } finally {
      delete g.__prefetch;
      if (!hadWindow) delete g.window;
    }
  });

  it("setQueryData supports updater functions", () => {
    setQueryData<number[]>("/api/admin/orders", [1]);
    setQueryData<number[]>("/api/admin/orders", (prev) => [...(prev ?? []), 2]);
    expect(getQueryState("/api/admin/orders").data).toEqual([1, 2]);
  });

  it("markStale resets freshness without dropping data", () => {
    setQueryData("/api/storefront", { a: 1 });
    markStale("/api/store");
    expect(getQueryState("/api/storefront").updatedAt).toBe(0);
    expect(getQueryState("/api/storefront").data).toEqual({ a: 1 });
  });

  it("clearPrivateQueries drops per-user data but keeps the public catalog", () => {
    setQueryData("/api/storefront", { public: true });
    setQueryData("/api/me", { user: 1 });
    setQueryData("/api/member/library", { library: [] });
    setQueryData("/api/admin/products", { products: [] });
    clearPrivateQueries();
    expect(getQueryState("/api/storefront").data).toEqual({ public: true });
    expect(getQueryState("/api/me").data).toBeUndefined();
    expect(getQueryState("/api/member/library").data).toBeUndefined();
    expect(getQueryState("/api/admin/products").data).toBeUndefined();
  });
});

describe("isPrivateKey", () => {
  it("classifies cache keys", () => {
    expect(isPrivateKey("/api/me")).toBe(true);
    expect(isPrivateKey("/api/member/dashboard")).toBe(true);
    expect(isPrivateKey("/api/orders/LNG-1")).toBe(true);
    expect(isPrivateKey("/api/storefront")).toBe(false);
    expect(isPrivateKey("/api/products/x")).toBe(false);
    expect(isPrivateKey("/api/memberships-public")).toBe(false);
  });
});

describe("withAccessToken", () => {
  it("returns the path unchanged when signed out", async () => {
    await expect(withAccessToken("/api/portal/download/abc")).resolves.toBe("/api/portal/download/abc");
  });
});
