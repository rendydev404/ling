import { Navigate } from "react-router";
import { useApi } from "@/lib/api";
import type { StorefrontBundle } from "@/lib/api-types";
import { useDocumentHead } from "@/lib/head";
import { isAffiliateProgramEnabled } from "@/lib/utils";
import { AffiliateJoinClient } from "@/components/affiliate/affiliate-join-client";
import { MemberSkeleton } from "@/components/app/skeletons";
import { PageError } from "@/components/app/states";

export function Component() {
  useDocumentHead({ title: "Gabung Affiliate" });
  const { data, error, refetch } = useApi<StorefrontBundle>("/api/storefront", { staleTime: 60_000 });

  if (!data) {
    if (error) return <PageError error={error} onRetry={refetch} />;
    return (
      <div className="mx-auto max-w-md px-4 py-12">
        <MemberSkeleton />
      </div>
    );
  }
  if (!isAffiliateProgramEnabled(data.settings)) return <Navigate to="/" replace />;
  return <AffiliateJoinClient />;
}
