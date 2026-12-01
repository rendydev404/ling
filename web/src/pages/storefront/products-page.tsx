import * as React from "react";
import { useApi } from "@/lib/api";
import type { StorefrontBundle } from "@/lib/api-types";
import { useDocumentHead } from "@/lib/head";
import { isAffiliateProgramEnabled } from "@/lib/utils";
import { resolveStoreTheme } from "@/lib/theme-presets";
import { ProductCatalogShowcase } from "@/components/storefront/product-catalog-showcase";
import { StoreAppShell } from "@/components/storefront/store-app-shell";
import { LibraryIllustration, VectorBackdrop } from "@/components/ui/illustrations";
import { ProductsSkeleton } from "@/components/app/skeletons";
import { PageError } from "@/components/app/states";

export function ProductsPage() {
  const { data, error, refetch } = useApi<StorefrontBundle>("/api/storefront", { staleTime: 60_000 });
  const settings = data?.settings;
  const theme = React.useMemo(() => (settings ? resolveStoreTheme(settings.theme_config) : null), [settings]);

  useDocumentHead({
    title: settings ? `Katalog Produk — ${settings.brand_name}` : undefined,
    description: settings ? settings.seo_config?.metaDescription || settings.bio : undefined,
  });

  if (!data || !settings || !theme) return error ? <PageError error={error} onRetry={refetch} /> : <ProductsSkeleton />;
  const products = data.products ?? [];

  return (
    <StoreAppShell
      brandName={settings.brand_name}
      handle={settings.handle}
      affiliateEnabled={isAffiliateProgramEnabled(settings)}
    >
      <main className="mx-auto w-full max-w-6xl space-y-5 px-4 pb-10 pt-4 sm:px-6 sm:pt-6">
        <section className="relative overflow-hidden rounded-[28px] bg-hero-brand p-5 text-white shadow-float sm:p-8">
          <VectorBackdrop className="absolute inset-0 h-full w-full" />
          <div className="relative flex items-center justify-between gap-4">
            <div className="min-w-0">
              <span className="inline-flex rounded-full bg-white/10 px-3 py-1 text-[11px] font-semibold ring-1 ring-white/20">
                {products.length} produk tersedia
              </span>
              <h1 className="mt-3 text-2xl font-bold tracking-tight sm:text-3xl">Katalog</h1>
              <p className="mt-1.5 max-w-md text-sm leading-relaxed text-white/80">
                Produk digital, kelas, sesi 1-on-1, sampai tiket event dari {settings.brand_name}. Akses dikirim
                otomatis setelah bayar.
              </p>
            </div>
            <LibraryIllustration className="hidden h-32 w-auto shrink-0 sm:block lg:h-40" />
          </div>
        </section>

        <ProductCatalogShowcase products={products} theme={theme} />
      </main>
    </StoreAppShell>
  );
}
