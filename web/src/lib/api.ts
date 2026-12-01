import * as React from "react";
import { getAccessToken } from "./auth-token";

/**
 * Tiny data layer for the SPA:
 *  - `apiFetch` adds `Authorization: Bearer <supabase access token>` when signed in.
 *  - `useApi` is a stale-while-revalidate hook over an in-memory cache (no extra library),
 *    deduping in-flight requests and consuming the early `window.__prefetch` promises started
 *    by the inline script in index.html.
 */

export class ApiError extends Error {
  status: number;
  body: unknown;
  constructor(message: string, status: number, body?: unknown) {
    super(message);
    this.name = "ApiError";
    this.status = status;
    this.body = body;
  }
}

export const NETWORK_ERROR_MESSAGE = "Tidak dapat terhubung ke server. Periksa koneksi internet lalu coba lagi.";

export async function apiFetch(path: string, init: RequestInit = {}): Promise<Response> {
  const headers = new Headers(init.headers);
  if (!headers.has("Authorization")) {
    const token = await getAccessToken().catch(() => null);
    if (token) headers.set("Authorization", `Bearer ${token}`);
  }
  const res = await fetch(path, { credentials: "same-origin", ...init, headers });
  const method = (init.method ?? "GET").toUpperCase();
  if (res.ok && method !== "GET" && path.startsWith("/api/admin/")) {
    // Admin writes change the catalog / settings: next visit to those pages refetches.
    markStale("/api/storefront");
    markStale("/api/products/");
    markStale("/api/admin/");
  }
  return res;
}

/** Parses a JSON response; non-2xx → ApiError carrying the server's `{ error }` message. */
export async function readJson<T>(res: Response): Promise<T> {
  let body: unknown = null;
  const text = await res.text();
  if (text) {
    try {
      body = JSON.parse(text);
    } catch {
      body = null;
    }
  }
  if (!res.ok) {
    const message =
      body && typeof body === "object" && typeof (body as { error?: unknown }).error === "string"
        ? (body as { error: string }).error
        : res.status === 404
        ? "Data tidak ditemukan."
        : res.status === 401
        ? "Sesi berakhir. Silakan masuk kembali."
        : res.status === 403
        ? "Akses ditolak."
        : `Server sedang bermasalah (${res.status}). Coba lagi sebentar.`;
    throw new ApiError(message, res.status, body);
  }
  if (body === null && text) {
    throw new ApiError("Respons server tidak valid.", res.status);
  }
  return body as T;
}

export async function apiJson<T>(path: string, init?: RequestInit): Promise<T> {
  let res: Response;
  try {
    res = await apiFetch(path, init);
  } catch {
    throw new ApiError(NETWORK_ERROR_MESSAGE, 0);
  }
  return readJson<T>(res);
}

/** URL for browser navigations (downloads) that cannot send headers: append `?access_token=`. */
export async function withAccessToken(path: string): Promise<string> {
  const token = await getAccessToken().catch(() => null);
  if (!token) return path;
  return `${path}${path.includes("?") ? "&" : "?"}access_token=${encodeURIComponent(token)}`;
}

// ---------------------------------------------------------------------------
// Cache
// ---------------------------------------------------------------------------

export interface QueryState<T = unknown> {
  data: T | undefined;
  error: ApiError | undefined;
  updatedAt: number;
  fetching: boolean;
}

interface Entry {
  state: QueryState;
  promise: Promise<unknown> | null;
  listeners: Set<() => void>;
}

const EMPTY: QueryState = { data: undefined, error: undefined, updatedAt: 0, fetching: false };
const MAX_ENTRIES = 60;
const cache = new Map<string, Entry>();

declare global {
  interface Window {
    __prefetch?: Record<string, Promise<Response> | undefined>;
  }
}

function getEntry(key: string): Entry {
  let entry = cache.get(key);
  if (!entry) {
    entry = { state: EMPTY, promise: null, listeners: new Set() };
    cache.set(key, entry);
    evict();
  }
  return entry;
}

function evict() {
  if (cache.size <= MAX_ENTRIES) return;
  const idle = [...cache.entries()]
    .filter(([, e]) => e.listeners.size === 0 && !e.promise)
    .sort((a, b) => a[1].state.updatedAt - b[1].state.updatedAt);
  for (const [key] of idle.slice(0, cache.size - MAX_ENTRIES)) cache.delete(key);
}

function setState(key: string, patch: Partial<QueryState>) {
  const entry = getEntry(key);
  entry.state = { ...entry.state, ...patch };
  entry.listeners.forEach((l) => l());
}

export function getQueryState<T>(key: string): QueryState<T> {
  return (cache.get(key)?.state ?? EMPTY) as QueryState<T>;
}

/** Takes (once) the early fetch started by index.html for this API path. */
export function takePrefetch(key: string): Promise<Response> | null {
  if (typeof window === "undefined" || !window.__prefetch) return null;
  const p = window.__prefetch[key];
  if (!p) return null;
  delete window.__prefetch[key];
  return p;
}

export function fetchQuery<T>(key: string, opts: { force?: boolean } = {}): Promise<T> {
  const entry = getEntry(key);
  if (entry.promise && !opts.force) return entry.promise as Promise<T>;

  const prefetched = takePrefetch(key);
  const run = async (): Promise<T> => {
    if (prefetched) {
      try {
        return await readJson<T>(await prefetched);
      } catch (err) {
        if (err instanceof ApiError && err.status !== 0) throw err;
        // Network failure on the early fetch: retry normally below.
      }
    }
    return apiJson<T>(key);
  };

  setState(key, { fetching: true });
  const promise = run().then(
    (data) => {
      if (entry.promise === promise) entry.promise = null;
      setState(key, { data, error: undefined, updatedAt: Date.now(), fetching: false });
      return data;
    },
    (err: unknown) => {
      if (entry.promise === promise) entry.promise = null;
      const error = err instanceof ApiError ? err : new ApiError(NETWORK_ERROR_MESSAGE, 0);
      setState(key, { error, fetching: false });
      throw error;
    }
  );
  entry.promise = promise;
  return promise;
}

/** Starts a fetch without awaiting it (e.g. on link hover); errors are kept in the cache. */
export function prefetchQuery(key: string, staleTime = 30_000) {
  const state = getQueryState(key);
  if (state.data !== undefined && Date.now() - state.updatedAt < staleTime) return;
  fetchQuery(key).catch(() => {});
}

export function setQueryData<T>(key: string, updater: T | ((prev: T | undefined) => T)) {
  const prev = getQueryState<T>(key).data;
  const data = typeof updater === "function" ? (updater as (p: T | undefined) => T)(prev) : updater;
  setState(key, { data, error: undefined, updatedAt: Date.now() });
}

/** Marks matching entries stale (refetched on their next mount) without refetching now. */
export function markStale(prefix: string) {
  for (const [key, entry] of cache) {
    if (key.startsWith(prefix)) entry.state = { ...entry.state, updatedAt: 0 };
  }
}

/** Marks matching entries stale and refetches the ones currently on screen. */
export function invalidateQueries(prefix: string) {
  for (const [key, entry] of cache) {
    if (!key.startsWith(prefix)) continue;
    entry.state = { ...entry.state, updatedAt: 0 };
    if (entry.listeners.size > 0) fetchQuery(key, { force: true }).catch(() => {});
  }
}

const PRIVATE_PREFIXES = ["/api/me", "/api/member", "/api/admin", "/api/affiliate", "/api/portal", "/api/orders", "/api/access"];

export function isPrivateKey(key: string): boolean {
  return PRIVATE_PREFIXES.some((p) => key === p || key.startsWith(`${p}/`) || key.startsWith(`${p}?`));
}

/** Drops all per-user data (sign-in/out, account switch). */
export function clearPrivateQueries() {
  for (const key of [...cache.keys()]) {
    if (isPrivateKey(key)) {
      const entry = cache.get(key)!;
      entry.promise = null;
      entry.state = EMPTY;
      entry.listeners.forEach((l) => l());
      if (entry.listeners.size === 0) cache.delete(key);
    }
  }
}

/** Test helper. */
export function __resetCache() {
  cache.clear();
}

// ---------------------------------------------------------------------------
// Hook
// ---------------------------------------------------------------------------

export interface UseApiResult<T> {
  data: T | undefined;
  error: ApiError | undefined;
  loading: boolean;
  fetching: boolean;
  refetch: () => Promise<T | undefined>;
  mutate: (updater: T | ((prev: T | undefined) => T)) => void;
}

const noopSubscribe = () => () => {};

export function useApi<T>(
  path: string | null,
  opts: {
    staleTime?: number;
    refetchOnFocus?: boolean;
    /**
     * Forget the data when the page unmounts, so the next visit always renders fresh server data.
     * For pages whose components copy the response into local state (admin managers, checkout).
     */
    dropOnUnmount?: boolean;
  } = {}
): UseApiResult<T> {
  const staleTime = opts.staleTime ?? 30_000;

  const subscribe = React.useCallback(
    (cb: () => void) => {
      if (!path) return noopSubscribe();
      const entry = getEntry(path);
      entry.listeners.add(cb);
      return () => {
        entry.listeners.delete(cb);
      };
    },
    [path]
  );
  const getSnapshot = React.useCallback(() => (path ? getQueryState<T>(path) : (EMPTY as QueryState<T>)), [path]);
  const state = React.useSyncExternalStore(subscribe, getSnapshot, getSnapshot);

  React.useEffect(() => {
    if (!path) return;
    const s = getQueryState(path);
    if (s.data === undefined || Date.now() - s.updatedAt > staleTime) {
      fetchQuery(path).catch(() => {});
    }
  }, [path, staleTime]);

  React.useEffect(() => {
    if (!path || !opts.refetchOnFocus) return;
    const onVisible = () => {
      if (document.visibilityState === "visible" && Date.now() - getQueryState(path).updatedAt > staleTime) {
        fetchQuery(path).catch(() => {});
      }
    };
    document.addEventListener("visibilitychange", onVisible);
    return () => document.removeEventListener("visibilitychange", onVisible);
  }, [path, staleTime, opts.refetchOnFocus]);

  React.useEffect(() => {
    if (!path || !opts.dropOnUnmount) return;
    return () => {
      // After React has removed this component's store subscription.
      queueMicrotask(() => {
        const entry = cache.get(path);
        if (entry && entry.listeners.size === 0) cache.delete(path);
      });
    };
  }, [path, opts.dropOnUnmount]);

  const refetch = React.useCallback(async () => {
    if (!path) return undefined;
    try {
      return await fetchQuery<T>(path, { force: true });
    } catch {
      return undefined;
    }
  }, [path]);

  const mutate = React.useCallback(
    (updater: T | ((prev: T | undefined) => T)) => {
      if (path) setQueryData<T>(path, updater);
    },
    [path]
  );

  return {
    data: state.data,
    error: state.error,
    loading: Boolean(path) && state.data === undefined && !state.error,
    fetching: state.fetching,
    refetch,
    mutate,
  };
}
