import { useApi } from "@/lib/api";
import type { AdminEbooksData } from "@/lib/api-types";
import { useDocumentHead } from "@/lib/head";
import { EbooksManager } from "@/components/admin/ebooks-manager";
import { AdminSkeleton } from "@/components/app/skeletons";
import { ErrorState } from "@/components/app/states";

export function Component() {
  useDocumentHead({ title: "Ebook & Reader · Admin", noindex: true });
  const { data, error, refetch } = useApi<AdminEbooksData>("/api/admin/ebooks", { staleTime: 0, dropOnUnmount: true });
  if (!data) return error ? <ErrorState error={error} onRetry={refetch} /> : <AdminSkeleton />;
  return <EbooksManager initialEbooks={data.ebooks ?? []} initialGrants={data.grants ?? []} products={data.products ?? []} />;
}
