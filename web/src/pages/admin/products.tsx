import { useApi } from "@/lib/api";
import type { AdminProductsData } from "@/lib/api-types";
import { useDocumentHead } from "@/lib/head";
import { isSupabaseConfigured } from "@/lib/supabase";
import { ProductsManager } from "@/components/admin/products-manager";
import { AdminSkeleton } from "@/components/app/skeletons";
import { ErrorState } from "@/components/app/states";

export function Component() {
  useDocumentHead({ title: "Produk & Layanan · Admin", noindex: true });
  const { data, error, refetch } = useApi<AdminProductsData>("/api/admin/products", { staleTime: 0, dropOnUnmount: true });
  if (!data) return error ? <ErrorState error={error} onRetry={refetch} /> : <AdminSkeleton />;
  return <ProductsManager initialProducts={data.products ?? []} isDemoMode={data.isDemoMode ?? !isSupabaseConfigured()} />;
}
