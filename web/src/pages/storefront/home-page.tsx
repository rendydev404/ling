import { useApi } from "@/lib/api";
import type { StorefrontBundle } from "@/lib/api-types";
import { useDocumentHead } from "@/lib/head";
import { BioStorefront } from "@/components/storefront/bio-storefront";
import { PixelScripts } from "@/components/marketing/pixel-scripts";
import { HomeSkeleton } from "@/components/app/skeletons";
import { PageError } from "@/components/app/states";

export function HomePage() {
  const { data, error, refetch } = useApi<StorefrontBundle>("/api/storefront", { staleTime: 60_000 });
  const settings = data?.settings;

  useDocumentHead({
    title: settings ? settings.seo_config?.metaTitle || `${settings.brand_name} — Storefront` : undefined,
    description: settings ? settings.seo_config?.metaDescription || settings.bio : undefined,
  });

  if (!data) return error ? <PageError error={error} onRetry={refetch} /> : <HomeSkeleton />;

  return (
    <>
      <PixelScripts pixels={data.settings.pixels_config} />
      <BioStorefront
        settings={data.settings}
        blocks={data.blocks ?? []}
        products={data.products ?? []}
        isDemoMode={data.isDemoMode}
        isMidtransActive={data.isMidtransActive}
      />
    </>
  );
}
