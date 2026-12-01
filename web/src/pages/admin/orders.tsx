import { useApi } from "@/lib/api";
import type { AdminOrdersData } from "@/lib/api-types";
import { useDocumentHead } from "@/lib/head";
import { isSupabaseConfigured } from "@/lib/supabase";
import { OrdersManager } from "@/components/admin/orders-manager";
import { AdminSkeleton } from "@/components/app/skeletons";
import { ErrorState } from "@/components/app/states";

export function Component() {
  useDocumentHead({ title: "Pesanan & Pengiriman · Admin", noindex: true });
  const { data, error, refetch } = useApi<AdminOrdersData>("/api/admin/orders", { staleTime: 0, dropOnUnmount: true });
  if (!data) return error ? <ErrorState error={error} onRetry={refetch} /> : <AdminSkeleton />;
  return <OrdersManager initialOrders={data.orders ?? []} isDemoMode={data.isDemoMode ?? !isSupabaseConfigured()} />;
}
