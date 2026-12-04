import { Navigate, useParams } from "react-router";
import { Loader2 } from "lucide-react";
import { useApi } from "@/lib/api";
import type { ReaderData } from "@/lib/api-types";
import { UUID_RE } from "@/lib/ebooks";
import { useDocumentHead } from "@/lib/head";
import { EbookReader } from "@/components/member/ebook-reader";
import { RequireAuth } from "@/components/app/guards";
import { NotFoundView, PageError } from "@/components/app/states";

function ReaderLoading() {
  return (
    <div className="flex min-h-screen items-center justify-center bg-canvas">
      <Loader2 className="h-8 w-8 animate-spin text-brand-600" />
    </div>
  );
}

function ReaderScreen({ id }: { id: string }) {
  const { data, error, refetch } = useApi<ReaderData>(`/api/member/ebooks/${id}/reader`, { staleTime: 0 });

  if (!data) {
    if (error?.status === 403) return <Navigate to="/member/ebooks?terkunci=1" replace />;
    if (error?.status === 404) return <NotFoundView title="Ebook tidak ditemukan" description="Ebook ini tidak ada atau sudah dihapus." />;
    if (error && error.status !== 401) return <PageError error={error} onRetry={refetch} />;
    return <ReaderLoading />;
  }

  const progress = data.progress;
  return (
    <EbookReader
      key={id}
      ebookId={id}
      title={data.ebook.title}
      author={data.ebook.author}
      watermark={data.watermark}
      initialPage={progress?.page ?? progress?.last_page ?? 1}
      initialBookmarks={progress?.bookmarks ?? []}
      fileUrl={`/api/reader/${id}`}
      downloadUrl={`/api/member/ebooks/${id}/download`}
      sessionUrl={`/api/member/ebooks/${id}/session`}
      progressUrl={`/api/member/ebooks/${id}/progress`}
    />
  );
}

export function Component() {
  const { id = "" } = useParams();
  useDocumentHead({ title: "Baca Ebook · Member Area", noindex: true });
  if (!UUID_RE.test(id)) return <NotFoundView title="Ebook tidak ditemukan" />;
  return (
    <RequireAuth>
      <ReaderScreen id={id} />
    </RequireAuth>
  );
}
