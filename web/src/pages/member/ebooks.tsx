import * as React from "react";
import { useSearchParams } from "react-router";
import { useApi } from "@/lib/api";
import type { MemberEbook } from "@/lib/ebooks";
import { useDocumentHead } from "@/lib/head";
import { MemberLibraryClient } from "@/components/member/library-client";
import { useToast } from "@/components/ui/custom-toast";
import { MemberSkeleton } from "@/components/app/skeletons";
import { ErrorState } from "@/components/app/states";

export function Component() {
  useDocumentHead({ title: "Perpustakaan Ebook · Member Area", noindex: true });
  const { data, error, refetch } = useApi<{ library: MemberEbook[] }>("/api/member/library");
  const [params, setParams] = useSearchParams();
  const { toast } = useToast();

  // The reader redirects here with ?terkunci=1 when the member has no access to that ebook.
  React.useEffect(() => {
    if (params.get("terkunci") !== "1") return;
    toast({ type: "info", title: "Ebook terkunci", description: "Beli produk terkait untuk membuka ebook ini." });
    const next = new URLSearchParams(params);
    next.delete("terkunci");
    setParams(next, { replace: true });
  }, [params, setParams, toast]);

  const ebooks = React.useMemo(
    () =>
      (data?.library ?? []).map((e) => ({
        ...e,
        file_size_bytes: e.file_size_bytes == null ? null : Number(e.file_size_bytes),
        buy_price: e.buy_price == null ? null : Number(e.buy_price),
        bookmarks: e.bookmarks ?? [],
      })),
    [data]
  );

  if (!data) return error ? <ErrorState error={error} onRetry={refetch} /> : <MemberSkeleton />;
  const owned = ebooks.filter((e) => e.is_owned).length;

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-semibold text-ink">Perpustakaan Ebook</h1>
        <p className="mt-1 text-sm font-medium text-muted">
          {owned} dari {ebooks.length} ebook sudah terbuka untuk Anda. Ebook terkunci bisa dibuka dengan membelinya.
        </p>
      </div>
      <MemberLibraryClient ebooks={ebooks} />
    </div>
  );
}
