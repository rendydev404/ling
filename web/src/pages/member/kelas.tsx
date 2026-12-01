import { Link } from "react-router";
import { CoverImage } from "@/components/ui/cover-image";
import { GraduationCap, PlayCircle } from "lucide-react";
import { Badge, Card, EmptyState } from "@/components/ui/controls";
import { useApi } from "@/lib/api";
import { useDocumentHead } from "@/lib/head";
import { MemberSkeleton } from "@/components/app/skeletons";
import { ErrorState } from "@/components/app/states";
import type { MemberCourse } from "@/lib/member-types";


export function Component() {
  useDocumentHead({ title: "Kelas Saya · Member Area", noindex: true });
  const { data, error, refetch } = useApi<{ courses: MemberCourse[] }>("/api/member/courses");
  if (!data) return error ? <ErrorState error={error} onRetry={refetch} /> : <MemberSkeleton />;
  const courses = data.courses ?? [];

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-semibold text-ink">Kelas Saya</h1>
        <p className="mt-1 text-sm font-medium text-muted">Lanjutkan belajar dan pantau progres setiap kelas.</p>
      </div>

      {courses.length === 0 ? (
        <EmptyState
          icon={<GraduationCap className="h-5 w-5" />}
          title="Belum ada kelas online"
          description="Kelas yang Anda beli akan terbuka di sini beserta pelacakan progres belajar."
        />
      ) : (
        <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
          {courses.map((c) => {
            const pct = c.total_lessons > 0 ? Math.round((c.completed_lessons / c.total_lessons) * 100) : 0;
            return (
              <Card key={c.product_id} className="flex flex-col overflow-hidden">
                <div className="relative aspect-video border-b border-line bg-iris-50">
                  {c.thumbnail_url ? (
                    <CoverImage src={c.thumbnail_url} alt="" sizes="96px" minWidth={128} maxWidth={256} className="h-full w-full object-cover" />
                  ) : (
                    <div className="flex h-full items-center justify-center">
                      <GraduationCap className="h-10 w-10 text-iris-700" />
                    </div>
                  )}
                  {pct >= 100 && (
                    <Badge variant="success" className="absolute left-3 top-3">
                      Selesai
                    </Badge>
                  )}
                </div>
                <div className="flex flex-1 flex-col gap-4 p-5">
                  <h3 className="line-clamp-2 text-base font-semibold text-ink">{c.title}</h3>
                  <div className="space-y-1.5">
                    <div className="flex justify-between text-xs font-bold">
                      <span className="text-muted">Progres</span>
                      <span className="text-brand-700">
                        {c.completed_lessons}/{c.total_lessons} materi ({pct}%)
                      </span>
                    </div>
                    <div className="h-3 w-full overflow-hidden rounded-md border border-line bg-surface-2">
                      <div className="h-full bg-brand-600" style={{ width: `${pct}%` }} />
                    </div>
                  </div>
                  <Link
                    to={`/portal/course/${c.slug}`}
                    className="mt-auto inline-flex h-10 items-center justify-center gap-2 rounded-xl border border-transparent bg-iris-600 text-xs font-semibold text-white shadow-card hover:bg-iris-700"
                  >
                    <PlayCircle className="h-4 w-4" />
                    {c.completed_lessons > 0 ? "Lanjutkan belajar" : "Mulai belajar"}
                  </Link>
                </div>
              </Card>
            );
          })}
        </div>
      )}
    </div>
  );
}
