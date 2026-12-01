import { useApi } from "@/lib/api";
import type { StorefrontBundle } from "@/lib/api-types";
import { useDocumentHead } from "@/lib/head";
import { PageBuilderClient } from "@/components/admin/page-builder-client";
import { AdminSkeleton } from "@/components/app/skeletons";
import { ErrorState } from "@/components/app/states";

export function Component() {
  useDocumentHead({ title: "Page Builder & Tema · Admin", noindex: true });
  const { data, error, refetch } = useApi<StorefrontBundle>("/api/admin/builder", { staleTime: 0, dropOnUnmount: true });
  if (!data) return error ? <ErrorState error={error} onRetry={refetch} /> : <AdminSkeleton />;
  return (
    <PageBuilderClient
      initialSettings={data.settings}
      initialBlocks={data.blocks ?? []}
      products={data.products ?? []}
      isDemoMode={data.isDemoMode}
    />
  );
}
