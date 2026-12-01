import * as React from "react";
import { Outlet } from "react-router";
import { useApi } from "@/lib/api";
import type { StorefrontBundle } from "@/lib/api-types";
import { DEFAULT_STORE_SETTINGS } from "@/lib/demo-data";
import { MemberShell } from "@/components/member/member-shell";
import { MemberSkeleton } from "@/components/app/skeletons";
import { RequireAuth, useMe } from "@/components/app/guards";
import { preloadMemberPages } from "@/routes/member-routes";

function MemberFrame() {
  const me = useMe();
  // Brand name only; the storefront bundle is CDN-cached and usually already in memory.
  const store = useApi<StorefrontBundle>("/api/storefront", { staleTime: 5 * 60_000 });

  React.useEffect(() => {
    // Warm the other member tabs once the browser is idle so tab switches are instant.
    const id = window.setTimeout(preloadMemberPages, 2500);
    return () => window.clearTimeout(id);
  }, []);

  return (
    <MemberShell
      brandName={store.data?.settings.brand_name ?? DEFAULT_STORE_SETTINGS.brand_name}
      memberName={me?.profile?.full_name ?? ""}
      memberEmail={me?.user.email ?? ""}
      isAdmin={me?.isAdmin ?? false}
    >
      <React.Suspense fallback={<MemberSkeleton />}>
        <Outlet />
      </React.Suspense>
    </MemberShell>
  );
}

export function Component() {
  return (
    <RequireAuth>
      <MemberFrame />
    </RequireAuth>
  );
}
