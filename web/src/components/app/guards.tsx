import * as React from "react";
import { Navigate, useLocation } from "react-router";
import { useApi } from "@/lib/api";
import type { MeResponse } from "@/lib/api-types";
import { hasStoredSession } from "@/lib/auth-token";
import { getSupabase, isSupabaseConfigured } from "@/lib/supabase";
import { loginRedirect } from "@/lib/nav";
import { PageError } from "./states";

const MeContext = React.createContext<MeResponse | null>(null);

/** Current user (`GET /api/me`) inside a guarded route; null while it is still loading. */
export function useMe(): MeResponse | null {
  return React.useContext(MeContext);
}

/**
 * Route guard backed by `GET /api/me` (port of requireAuth / requireAdmin).
 * With a stored session the children render optimistically so their own data requests run in
 * parallel with /api/me; a 401 sends the user to /login?next=…, a non-admin on /admin goes home.
 */
export function RequireAuth({ admin = false, children }: { admin?: boolean; children: React.ReactNode }) {
  const location = useLocation();
  const configured = isSupabaseConfigured();
  const stored = configured && hasStoredSession();
  const me = useApi<MeResponse>(stored ? "/api/me" : null, { staleTime: 60_000, refetchOnFocus: true });

  React.useEffect(() => {
    // Loads supabase-js so the session auto-refreshes while the user stays on the page.
    if (configured) void getSupabase();
  }, [configured]);

  const login = loginRedirect(location.pathname, location.search);

  if (!configured) {
    // Demo mode (no Supabase env): the old admin layout skipped auth; member pages required login.
    return admin ? <>{children}</> : <Navigate to={login} replace />;
  }
  if (!stored || me.error?.status === 401) return <Navigate to={login} replace />;
  if (admin && (me.error?.status === 403 || (me.data && !me.data.isAdmin))) return <Navigate to="/" replace />;
  if (me.error && !me.data) return <PageError error={me.error} onRetry={me.refetch} />;

  return <MeContext.Provider value={me.data ?? null}>{children}</MeContext.Provider>;
}
