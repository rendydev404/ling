import { Navigate } from "react-router";
import { useApi } from "@/lib/api";
import type { AffiliateMeData } from "@/lib/api-types";
import { useDocumentHead } from "@/lib/head";
import { AffiliateDashboardClient } from "@/components/affiliate/affiliate-dashboard-client";
import { RequireAuth } from "@/components/app/guards";
import { MemberSkeleton } from "@/components/app/skeletons";
import { PageError } from "@/components/app/states";

function AffiliateScreen() {
  const { data, error, refetch } = useApi<AffiliateMeData>("/api/affiliate/me");

  if (!data) {
    if (error && error.status !== 401) return <PageError error={error} onRetry={refetch} />;
    return (
      <div className="mx-auto max-w-5xl px-4 py-8">
        <MemberSkeleton />
      </div>
    );
  }
  if (!data.programEnabled) return <Navigate to="/" replace />;
  if (!data.affiliate) return <Navigate to="/affiliate/join" replace />;

  return <AffiliateDashboardClient affiliate={data.affiliate} products={data.products ?? []} isDemoMode={false} />;
}

export function Component() {
  useDocumentHead({ title: "Dashboard Affiliate", noindex: true });
  return (
    <RequireAuth>
      <AffiliateScreen />
    </RequireAuth>
  );
}
