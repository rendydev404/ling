import { useParams } from "react-router";
import { useApi } from "@/lib/api";
import type { CoursePortalData } from "@/lib/api-types";
import { useDocumentHead } from "@/lib/head";
import { CoursePlayerClient } from "@/components/portal/course-player-client";
import { RequireAuth } from "@/components/app/guards";
import { MemberSkeleton } from "@/components/app/skeletons";
import { NotFoundView, PageError } from "@/components/app/states";

function CourseScreen({ slug }: { slug: string }) {
  const { data, error, refetch } = useApi<CoursePortalData>(`/api/portal/course/${encodeURIComponent(slug)}`, { dropOnUnmount: true });
  useDocumentHead({ title: data ? `${data.product.title} · Kelas` : "Kelas Online", noindex: true });

  if (!data) {
    if (error?.status === 404) return <NotFoundView title="Kelas tidak ditemukan" description="Kelas ini tidak ada atau belum dipublikasikan." />;
    if (error && error.status !== 401) return <PageError error={error} onRetry={refetch} />;
    return (
      <div className="mx-auto max-w-6xl px-4 py-8">
        <MemberSkeleton />
      </div>
    );
  }

  return (
    <CoursePlayerClient
      key={data.product.id}
      productId={data.product.id}
      courseTitle={data.product.title}
      sections={data.sections ?? []}
      initialCompletedIds={data.completedLessonIds ?? []}
      isDemoMode={Boolean(data.isDemoMode)}
    />
  );
}

export function Component() {
  const { slug = "" } = useParams();
  return (
    <RequireAuth>
      <CourseScreen slug={slug} />
    </RequireAuth>
  );
}
