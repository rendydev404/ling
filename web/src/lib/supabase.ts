import type { SupabaseClient } from "@supabase/supabase-js";
import { registerTokenProvider } from "./auth-token";
import { clearPrivateQueries } from "./api";

/**
 * Browser Supabase client, created lazily. `@supabase/supabase-js` is pulled in with a dynamic
 * import so it only ships in the auth / member / admin chunks — storefront pages never load it.
 */

const url = import.meta.env.NEXT_PUBLIC_SUPABASE_URL as string | undefined;
const anonKey = import.meta.env.NEXT_PUBLIC_SUPABASE_ANON_KEY as string | undefined;

export function isSupabaseConfigured(): boolean {
  return Boolean(url && anonKey && !url.includes("your-project-ref"));
}

let clientPromise: Promise<SupabaseClient | null> | null = null;

export function getSupabase(): Promise<SupabaseClient | null> {
  if (!isSupabaseConfigured()) return Promise.resolve(null);
  if (!clientPromise) {
    clientPromise = import("@supabase/supabase-js").then(({ createClient }) => {
      const client = createClient(url!, anonKey!, {
        auth: {
          persistSession: true,
          autoRefreshToken: true,
          detectSessionInUrl: true,
          flowType: "pkce",
        },
      });
      registerTokenProvider(async () => {
        const { data } = await client.auth.getSession();
        return data.session?.access_token ?? null;
      });
      let lastUserId: string | null | undefined;
      client.auth.onAuthStateChange((event, session) => {
        const userId = session?.user?.id ?? null;
        // Per-user data must never leak between accounts on a shared device.
        if (event === "SIGNED_OUT" || (lastUserId !== undefined && userId !== lastUserId)) {
          clearPrivateQueries();
        }
        lastUserId = userId;
      });
      return client;
    });
  }
  return clientPromise;
}

export async function signOut(): Promise<void> {
  const client = await getSupabase();
  if (client) await client.auth.signOut().catch(() => {});
  clearPrivateQueries();
}
