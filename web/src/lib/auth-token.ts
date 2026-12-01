/**
 * Storefront-safe access-token lookup.
 *
 * Reads the session supabase-js persists in localStorage WITHOUT importing supabase-js, so public
 * pages (home, catalog, checkout) can still attach `Authorization: Bearer` for signed-in buyers.
 * When the auth/member/admin chunks have loaded the real client, it registers itself here and
 * becomes the source of truth (it refreshes expired tokens automatically).
 */

type TokenProvider = () => Promise<string | null>;

let provider: TokenProvider | null = null;

export function registerTokenProvider(fn: TokenProvider | null) {
  provider = fn;
}

interface StoredSession {
  access_token?: string;
  refresh_token?: string;
  expires_at?: number;
}

/** supabase-js v2 default storage key: `sb-<project-ref>-auth-token`. */
export function supabaseStorageKey(url: string | undefined): string | null {
  if (!url) return null;
  try {
    return `sb-${new URL(url).hostname.split(".")[0]}-auth-token`;
  } catch {
    return null;
  }
}

export function parseStoredSession(raw: string | null): StoredSession | null {
  if (!raw) return null;
  try {
    const parsed = JSON.parse(raw) as StoredSession | { currentSession?: StoredSession };
    const session = "currentSession" in parsed && parsed.currentSession ? parsed.currentSession : (parsed as StoredSession);
    return typeof session.access_token === "string" ? session : null;
  } catch {
    return null;
  }
}

/** Token is usable when it expires more than `skewSec` from now (unknown expiry = usable). */
export function isSessionFresh(session: StoredSession, nowSec = Date.now() / 1000, skewSec = 30): boolean {
  if (typeof session.expires_at !== "number") return true;
  return session.expires_at - nowSec > skewSec;
}

function readStoredSession(): StoredSession | null {
  try {
    const key = supabaseStorageKey(import.meta.env.NEXT_PUBLIC_SUPABASE_URL);
    if (key) return parseStoredSession(localStorage.getItem(key));
    for (let i = 0; i < localStorage.length; i += 1) {
      const k = localStorage.key(i);
      if (k && /^sb-.+-auth-token$/.test(k)) return parseStoredSession(localStorage.getItem(k));
    }
  } catch {
    /* storage blocked (private mode) */
  }
  return null;
}

/** True when a session is stored locally (cheap; no network, no supabase-js). */
export function hasStoredSession(): boolean {
  return readStoredSession() !== null;
}

export async function getAccessToken(): Promise<string | null> {
  if (provider) return provider();
  const session = readStoredSession();
  if (!session?.access_token) return null;
  if (isSessionFresh(session)) return session.access_token;
  if (!session.refresh_token) return null;
  // Stale stored session: only now pull in supabase-js to refresh it.
  const { getSupabase } = await import("./supabase");
  const client = await getSupabase();
  if (!client) return null;
  const { data } = await client.auth.getSession();
  return data.session?.access_token ?? null;
}
