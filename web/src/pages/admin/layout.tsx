import * as React from "react";
import { Outlet } from "react-router";
import { useApi } from "@/lib/api";
import type { AdminShellData } from "@/lib/api-types";
import { DEFAULT_STORE_SETTINGS } from "@/lib/demo-data";
import { isSupabaseConfigured } from "@/lib/supabase";
import { AdminShell } from "@/components/admin/admin-shell";
import { AdminSkeleton } from "@/components/app/skeletons";
import { RequireAuth } from "@/components/app/guards";
import { preloadAdminPages } from "@/routes/admin-routes";

function AdminFrame() {
  const { data } = useApi<AdminShellData>("/api/admin/shell", { staleTime: 5 * 60_000 });

  React.useEffect(() => {
    const id = window.setTimeout(preloadAdminPages, 2500);
    return () => window.clearTimeout(id);
  }, []);

  return (
    <AdminShell
      brandName={data?.settings?.brand_name ?? DEFAULT_STORE_SETTINGS.brand_name}
      isDemoMode={data?.isDemoMode ?? !isSupabaseConfigured()}
      isMidtransActive={data?.isMidtransActive}
    >
      <React.Suspense fallback={<AdminSkeleton />}>
        <Outlet />
      </React.Suspense>
    </AdminShell>
  );
}

export function Component() {
  return (
    <RequireAuth admin>
      <AdminFrame />
    </RequireAuth>
  );
}
