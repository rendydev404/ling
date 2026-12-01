import { useApi } from "@/lib/api";
import type { AdminIntegrationsData } from "@/lib/api-types";
import { useDocumentHead } from "@/lib/head";
import { isSupabaseConfigured } from "@/lib/supabase";
import { IntegrationsClient } from "@/components/admin/integrations-client";
import { AdminSkeleton } from "@/components/app/skeletons";
import { ErrorState } from "@/components/app/states";

export function Component() {
  useDocumentHead({ title: "Pixel & Webhooks · Admin", noindex: true });
  const { data, error, refetch } = useApi<AdminIntegrationsData>("/api/admin/integrations", { staleTime: 0, dropOnUnmount: true });
  if (!data) return error ? <ErrorState error={error} onRetry={refetch} /> : <AdminSkeleton />;
  return (
    <IntegrationsClient
      initialSettings={data.settings}
      initialWebhooks={data.webhooks ?? []}
      isDemoMode={data.isDemoMode ?? !isSupabaseConfigured()}
      midtransConfig={data.midtransConfig}
      configuredMethods={data.configuredMethods ?? []}
      initialChannels={data.channels ?? {}}
      initialDetectedAt={data.detectedAt ?? null}
    />
  );
}
