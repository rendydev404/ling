import * as React from "react";
import { Link } from "react-router";
import { BookOpen, BookOpenCheck, Download, Gift, Loader2, Lock, ShoppingCart } from "lucide-react";
import { withAccessToken } from "@/lib/api";
import { formatIDR } from "@/lib/utils";
import { cn } from "@/lib/cn";
import { ACCESS_LABEL, coverUrl, ebookDownloadPath, ebookProgressPct, type MemberEbook } from "@/lib/ebooks";

export function MemberEbookCover({
  ebook,
  locked = false,
  className,
  priority = false,
}: {
  ebook: Pick<MemberEbook, "id" | "title" | "has_cover" | "updated_at">;
  locked?: boolean;
  className?: string;
  priority?: boolean;
}) {
  const src = ebook.has_cover ? coverUrl(ebook.id, ebook.updated_at) : null;
  const [failedSrc, setFailedSrc] = React.useState<string | null>(null);
  const showImage = Boolean(src && src !== failedSrc);

  return (
    <div
      className={cn(
        "relative aspect-[3/4] overflow-hidden rounded-xl border border-line bg-iris-50",
        className
      )}
    >
      {showImage && src ? (
        <img
          src={src}
          alt={`Cover ${ebook.title}`}
          loading={priority ? "eager" : "lazy"}
          decoding="async"
          draggable={false}
          onError={() => setFailedSrc(src)}
          className={cn("h-full w-full select-none object-cover", locked && "brightness-[0.55] saturate-50")}
        />
      ) : (
        <div className={cn("flex h-full w-full flex-col items-center justify-center gap-2 p-3 text-center", locked && "opacity-60")}>
          <BookOpen className="h-8 w-8 text-iris-700" />
          <span className="line-clamp-4 text-xs font-semibold text-ink">{ebook.title}</span>
        </div>
      )}
      {locked && (
        <div className="absolute right-2 top-2">
          <span className="flex h-9 w-9 items-center justify-center rounded-full bg-white/95 shadow-raised">
            <Lock className="h-4 w-4 text-ink" />
          </span>
        </div>
      )}
    </div>
  );
}

export function MemberEbookCard({ ebook }: { ebook: MemberEbook }) {
  const [downloading, setDownloading] = React.useState(false);

  if (!ebook.is_owned) return <LockedEbookCard ebook={ebook} />;

  const pct = ebookProgressPct(ebook);
  const started = Boolean(ebook.last_read_at);
  const finished = pct >= 100;

  async function handleDownload() {
    if (downloading) return;
    setDownloading(true);
    try {
      const url = await withAccessToken(ebookDownloadPath(ebook.id));
      const a = document.createElement("a");
      a.href = url;
      a.download = "";
      a.rel = "noopener";
      document.body.appendChild(a);
      a.click();
      a.remove();
    } finally {
      setTimeout(() => setDownloading(false), 1200);
    }
  }

  return (
    <div className="group flex flex-col">
      <Link to={`/member/baca/${ebook.id}`} className="block transition-transform group-hover:-translate-y-1">
        <div className="relative">
          <MemberEbookCover ebook={ebook} className="shadow-raised" />
          {ebook.access_source && (
            <span
              className={cn(
                "absolute left-2 top-2 inline-flex items-center gap-1 rounded-md border border-line px-1.5 py-0.5 text-[10px] font-bold uppercase",
                ebook.access_source === "gift" ? "bg-warm-100" : ebook.access_source === "membership" ? "bg-iris-100" : "bg-brand-100"
              )}
            >
              {ebook.access_source === "gift" && <Gift className="h-3 w-3" />}
              {ACCESS_LABEL[ebook.access_source]}
            </span>
          )}
        </div>
      </Link>
      <div className="mt-3 flex flex-1 flex-col">
        <h3 className="break-words text-sm font-semibold leading-snug text-ink">{ebook.title}</h3>
        {ebook.author && <p className="mt-0.5 break-words text-xs font-medium text-muted">{ebook.author}</p>}
        <div className="mb-3 mt-2 space-y-1">
          <div className="h-2 w-full overflow-hidden rounded-sm border border-line bg-surface-2">
            <div className="h-full bg-brand-600" style={{ width: `${pct}%` }} />
          </div>
          <p className="text-[11px] font-bold text-muted">
            {finished ? "Selesai dibaca" : started ? `Hlm ${ebook.last_page} · ${pct}%` : "Belum dibaca"}
          </p>
        </div>
        <div className="mt-auto flex items-center gap-1.5">
          <Link
            to={`/member/baca/${ebook.id}`}
            className="inline-flex h-9 flex-1 items-center justify-center gap-1.5 rounded-lg border border-transparent bg-brand-600 px-3 text-xs font-semibold text-white shadow-card transition-all hover:bg-brand-700"
          >
            {finished ? <BookOpenCheck className="h-3.5 w-3.5" /> : <BookOpen className="h-3.5 w-3.5" />}
            {finished ? "Baca lagi" : started ? "Lanjut baca" : "Mulai baca"}
          </Link>
          <button
            type="button"
            onClick={handleDownload}
            disabled={downloading}
            title="Unduh PDF"
            aria-label={`Unduh PDF ${ebook.title}`}
            className="inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-lg border border-line bg-white text-ink shadow-card transition-colors hover:bg-brand-50 disabled:opacity-50 cursor-pointer"
          >
            {downloading ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : <Download className="h-3.5 w-3.5" />}
          </button>
        </div>
      </div>
    </div>
  );
}

function LockedEbookCard({ ebook }: { ebook: MemberEbook }) {
  return (
    <div className="flex flex-col">
      <MemberEbookCover ebook={ebook} locked className="shadow-raised" />
      <div className="mt-3 flex flex-1 flex-col">
        <p className="mb-3 inline-flex items-center gap-1 text-[11px] font-bold uppercase tracking-wide text-iris-700">
          <Lock className="h-3 w-3" /> Terkunci
        </p>
        {ebook.buy_slug ? (
          <Link
            to={`/p/${ebook.buy_slug}`}
            className="mt-auto inline-flex h-9 items-center justify-center gap-1.5 rounded-lg border border-transparent bg-iris-600 px-3 text-xs font-semibold text-white shadow-card transition-all hover:bg-iris-700"
          >
            <ShoppingCart className="h-3.5 w-3.5" />
            {ebook.buy_price != null && ebook.buy_price > 0 ? `Beli ${formatIDR(ebook.buy_price)}` : "Buka akses"}
          </Link>
        ) : (
          <span className="mt-auto inline-flex h-9 items-center justify-center rounded-lg border border-dashed border-line px-3 text-[11px] font-semibold text-muted">
            Segera tersedia
          </span>
        )}
      </div>
    </div>
  );
}
