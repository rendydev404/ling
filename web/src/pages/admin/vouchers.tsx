import { useApi } from "@/lib/api";
import type { AdminVouchersData } from "@/lib/api-types";
import { useDocumentHead } from "@/lib/head";
import { isSupabaseConfigured } from "@/lib/supabase";
import { VouchersManager } from "@/components/admin/vouchers-manager";
import { AdminSkeleton } from "@/components/app/skeletons";
import { ErrorState } from "@/components/app/states";

export function Component() {
  useDocumentHead({ title: "Voucher & Kupon · Admin", noindex: true });
  const { data, error, refetch } = useApi<AdminVouchersData>("/api/admin/vouchers", { staleTime: 0, dropOnUnmount: true });
  if (!data) return error ? <ErrorState error={error} onRetry={refetch} /> : <AdminSkeleton />;
  return <VouchersManager initialVouchers={data.vouchers ?? []} isDemoMode={data.isDemoMode ?? !isSupabaseConfigured()} />;
}
