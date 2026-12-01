import * as React from "react";
import { Link } from "react-router";
import { ArrowLeft, CheckCircle2, Circle, FileText, PlayCircle } from "lucide-react";
import { apiFetch } from "@/lib/api";
import type { CourseLesson, CourseSection } from "@/types/database";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/controls";
import { useToast } from "@/components/ui/custom-toast";
import { getYouTubeEmbedUrl } from "@/lib/utils";

export function CoursePlayerClient({
  productId,
  courseTitle,
  sections,
  initialCompletedIds,
  isDemoMode,
}: {
  productId: string;
  courseTitle: string;
  sections: CourseSection[];
  initialCompletedIds: string[];
  isDemoMode: boolean;
}) {
  const { toast } = useToast();
  const allLessons = React.useMemo(
    () => sections.flatMap((s) => s.lessons ?? []),
    [sections]
  );

  const [activeLesson, setActiveLesson] = React.useState<CourseLesson | null>(
    allLessons[0] ?? null
  );
  const [completedIds, setCompletedIds] = React.useState<Set<string>>(
    new Set(initialCompletedIds)
  );
  const [saving, setSaving] = React.useState(false);

  const progressPct =
    allLessons.length > 0
      ? Math.round((completedIds.size / allLessons.length) * 100)
      : 0;

  async function toggleLessonComplete(lessonId: string) {
    const next = new Set(completedIds);
    const willComplete = !next.has(lessonId);
    if (willComplete) next.add(lessonId);
    else next.delete(lessonId);
    setCompletedIds(next);

    if (isDemoMode) {
      toast({
        type: "success",
        title: willComplete ? "Materi ditandai selesai" : "Status selesai dibatalkan",
      });
      return;
    }

    setSaving(true);
    try {
      await apiFetch("/api/portal/course/progress", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ productId, lessonId, completed: willComplete }),
      });
    } finally {
      setSaving(false);
    }
  }

  const embedUrl = activeLesson?.video_url
    ? getYouTubeEmbedUrl(activeLesson.video_url)
    : null;

  return (
    <div className="min-h-screen text-ink">
      <header className="sticky top-0 z-20 border-b border-line bg-white">
        <div className="mx-auto flex h-14 max-w-6xl items-center justify-between px-4">
          <Link
            to="/member/kelas"
            className="inline-flex items-center gap-1.5 rounded-lg border border-line bg-white px-2.5 py-1 text-xs font-semibold text-ink shadow-card hover:bg-brand-50"
          >
            <ArrowLeft className="h-4 w-4" />
            Member Area
          </Link>
          <div className="flex items-center gap-3">
            <span className="text-xs font-semibold text-ink">Progres: {progressPct}%</span>
            <div className="hidden sm:block w-28 h-3 rounded-md border border-line bg-surface-2 overflow-hidden">
              <div
                className="h-full bg-brand-600 transition-all"
                style={{ width: `${progressPct}%` }}
              />
            </div>
          </div>
        </div>
      </header>

      <main className="mx-auto max-w-6xl px-4 py-6 grid grid-cols-1 lg:grid-cols-12 gap-6 items-start">
        {/* Video / Content Stage */}
        <div className="lg:col-span-8 space-y-4">
          <Card className="overflow-hidden">
            {embedUrl ? (
              <div className="aspect-video w-full border-b border-transparent bg-ink">
                <iframe
                  src={embedUrl}
                  title={activeLesson?.title ?? "Video Materi"}
                  className="h-full w-full"
                  allow="accelerometer; autoplay; clipboard-write; encrypted-media; gyroscope; picture-in-picture"
                  allowFullScreen
                />
              </div>
            ) : (
              <div className="flex aspect-video w-full flex-col items-center justify-center border-b border-transparent bg-ink text-white px-6 text-center">
                <FileText className="h-10 w-10 text-brand-400 mb-3" />
                <p className="text-base font-semibold">{activeLesson?.title ?? courseTitle}</p>
                <p className="mt-1 text-xs font-medium text-[#cbd5e1]">
                  Materi Teks & Panduan Praktik
                </p>
              </div>
            )}

            {activeLesson && (
              <div className="p-6 space-y-4">
                <div className="flex flex-col sm:flex-row sm:items-center sm:justify-between gap-3">
                  <div>
                    <p className="text-xs font-semibold uppercase tracking-wider text-iris-700">
                      {courseTitle}
                    </p>
                    <h1 className="text-lg font-semibold text-ink">
                      {activeLesson.title}
                    </h1>
                  </div>
                  <Button
                    size="sm"
                    variant={completedIds.has(activeLesson.id) ? "outline" : "primary"}
                    isLoading={saving}
                    onClick={() => toggleLessonComplete(activeLesson.id)}
                  >
                    <CheckCircle2 className="h-4 w-4" />
                    {completedIds.has(activeLesson.id) ? "Selesai Dipelajari" : "Tandai Selesai"}
                  </Button>
                </div>

                {activeLesson.body_markdown && (
                  <div className="border-t border-line pt-4 text-sm font-medium leading-relaxed text-ink-2 whitespace-pre-line">
                    {activeLesson.body_markdown}
                  </div>
                )}
              </div>
            )}
          </Card>
        </div>

        {/* Curriculum Sidebar */}
        <div className="lg:col-span-4 space-y-3">
          <Card className="p-4">
            <h2 className="text-sm font-semibold uppercase tracking-wider text-ink mb-3">
              Daftar Kurikulum
            </h2>
            <div className="space-y-4">
              {sections.map((sec) => (
                <div key={sec.id} className="space-y-1.5">
                  <p className="text-xs font-semibold text-iris-700 uppercase tracking-wider">
                    {sec.title}
                  </p>
                  <div className="space-y-1.5">
                    {(sec.lessons ?? []).map((lesson) => {
                      const isActive = activeLesson?.id === lesson.id;
                      const isDone = completedIds.has(lesson.id);
                      return (
                        <button
                          key={lesson.id}
                          type="button"
                          onClick={() => setActiveLesson(lesson)}
                          className={`flex w-full items-center gap-2.5 rounded-xl border px-3 py-2.5 text-left text-xs transition-all cursor-pointer ${
 isActive
 ? "border-transparent bg-brand-600 text-white font-semibold shadow-card"
 : "border-line bg-white text-ink font-semibold hover:bg-iris-50"
 }`}
                        >
                          {isDone ? (
                            <CheckCircle2 className="h-4 w-4 shrink-0 text-ink" />
                          ) : lesson.content_type === "video" ? (
                            <PlayCircle className="h-4 w-4 shrink-0 text-iris-700" />
                          ) : (
                            <Circle className="h-4 w-4 shrink-0 text-muted" />
                          )}
                          <span className="min-w-0 flex-1 break-words">{lesson.title}</span>
                          <span className="text-[11px] font-bold">
                            {lesson.duration_minutes}m
                          </span>
                        </button>
                      );
                    })}
                  </div>
                </div>
              ))}
            </div>
          </Card>
        </div>
      </main>
    </div>
  );
}
