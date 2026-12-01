import { useParams } from "react-router";
import { useApi } from "@/lib/api";
import type { CheckoutConfig } from "@/lib/api-types";
import { useDocumentHead } from "@/lib/head";
import { CheckoutClient } from "@/components/checkout/checkout-client";
import { CheckoutSkeleton } from "@/components/app/skeletons";
import { NotFoundView, PageError } from "@/components/app/states";

export function Component() {
  const { slug = "" } = useParams();
  // no-store server side (live stock + active payment channels): always revalidate on mount.
  const { data, error, refetch } = useApi<CheckoutConfig>(`/api/checkout-config/${encodeURIComponent(slug)}`, {
    staleTime: 0,
    dropOnUnmount: true,
  });

  useDocumentHead({
    title: data ? `Checkout ${data.product.title} — ${data.settings.brand_name}` : undefined,
    noindex: true,
  });

  if (!data) {
    if (error?.status === 404) return <NotFoundView title="Produk tidak ditemukan" description="Produk ini tidak ada atau belum dipublikasikan." />;
    if (error) return <PageError error={error} onRetry={refetch} />;
    return <CheckoutSkeleton />;
  }

  return (
    <CheckoutClient
      key={data.product.id}
      product={data.product}
      variants={data.variants ?? []}
      availability={data.availability ?? []}
      orderBumpProduct={data.orderBumpProduct ?? null}
      settings={data.settings}
      enabledPaymentMethods={data.enabledPaymentMethods ?? []}
    />
  );
}
