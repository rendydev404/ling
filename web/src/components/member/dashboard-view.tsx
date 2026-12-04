import * as React from "react";
import { Link } from "react-router";
import {
  ArrowRight,
  BookOpen,
  CalendarClock,
  Crown,
  Download,
  GraduationCap,
  Loader2,
  Lock,
  ShoppingBag,
  Sparkles,
} from "lucide-react";
import { withAccessToken } from "@/lib/api";
import { Badge, Card, EmptyState } from "@/components/ui/controls";
import type { MemberBooking, MemberCourse, MemberMembership, MemberOrder, MemberTicket } from "@/lib/member-types";
import type { MemberEbook } from "@/lib/ebooks";
import { ebookDownloadPath, ebookProgressPct } from "@/lib/ebooks";
import { formatDateID, formatIDR } from "@/lib/utils";
import { cn } from "@/lib/cn";
import { MemberEbookCard, MemberEbookCover } from "./ebook-card";
import { LibraryIllustration, VectorBackdrop } from "@/components/ui/illustrations";

function greeting() {
  const h = Number(new Intl.DateTimeFormat("id-ID", { hour: "numeric", hour12: false, timeZone: "Asia/Jakarta" }).format(new Date()));
  if (h < 11) return "Selamat pagi";
  if (h < 15) return "Selamat siang";
  if (h < 19) return "Selamat sore";
  return "Selamat malam";
}

export interface MemberDashboardData {
  displayName: string;
  library: MemberEbook[];
  orders: MemberOrder[];
  courses: MemberCourse[];
  memberships: MemberMembership[];
  schedule: { bookings: MemberBooking[]; tickets: MemberTicket[] };
}

export function MemberDashboardView({ displayName, library, orders, courses, memberships, schedule }: MemberDashboardData) {
  const [downloadingId, setDownloadingId] = React.useState<string | null>(null);

  async function handleDownloadEbook(ebookId: string) {
    if (downloadingId) return;
    setDownloadingId(ebookId);
    try {
      const url = await withAccessToken(ebookDownloadPath(ebookId));
      const a = document.createElement("a");
      a.href = url;
      a.download = "";
      a.rel = "noopener";
      document.body.appendChild(a);
      a.click();
      a.remove();
    } finally {
      setTimeout(() => setDownloadingId(null), 1200);
    }
  }
  const owned = library.filter((e) => e.is_owned);
  const locked = library.filter((e) => !e.is_owned);
  const recent = owned.filter((e) => e.last_read_at).slice(0, 5);
  const current = recent[0];
  const others = owned.filter((e) => e.id !== current?.id);
  const shelf = (others.length ? others : owned).slice(0, 4);
  const activeMemberships = memberships.filter((m) => m.status === "active");
  const today = new Date().toISOString().slice(0, 10);
  const upcoming = [
    ...schedule.bookings
      .filter((b) => b.booking_date >= today && b.status !== "cancelled")
      .map((b) => ({ id: b.id, title: b.product_title, when: `${formatDateID(b.booking_date)} · ${b.start_time} WIB`, kind: "1-on-1" })),
    ...schedule.tickets
      .filter((t) => !t.event_date || t.event_date.slice(0, 10) >= today)
      .map((t) => ({ id: t.id, title: t.product_title, when: t.event_date ? formatDateID(t.event_date) : "Jadwal menyusul", kind: t.ticket_code })),
  ].slice(0, 3);

  const stats = [
    { label: "Ebook saya", value: owned.length, icon: BookOpen, href: "/member/ebooks", tone: "bg-brand-50 text-brand-700" },
    { label: "Kelas", value: courses.length, icon: GraduationCap, href: "/member/kelas", tone: "bg-iris-50 text-iris-700" },
    { label: "Membership aktif", value: activeMemberships.length, icon: Crown, href: "/member/membership", tone: "bg-warm-50 text-warm-700" },
    { label: "Pesanan", value: orders.length >= 5 ? "5+" : orders.length, icon: ShoppingBag, href: "/member/pesanan", tone: "bg-accent-50 text-accent-700" },
  ];

  return (
    <div className="space-y-6">
      <section className="relative overflow-hidden rounded-[28px] bg-hero-brand p-5 text-white shadow-float sm:p-7">
        <VectorBackdrop className="absolute inset-0 h-full w-full" />
        <div className="relative flex items-center justify-between gap-4">
          <div className="min-w-0">
            <p className="text-sm font-medium text-white/75">{greeting()} 👋</p>
            <h1 className="mt-0.5 truncate text-2xl font-bold tracking-tight sm:text-3xl">{displayName}</h1>
            <p className="mt-1.5 max-w-sm text-sm text-white/80">Semua ebook, kelas, dan pesanan Anda ada di sini.</p>
          </div>
          <LibraryIllustration className="h-24 w-auto shrink-0 sm:h-32" />
        </div>
      </section>

      <div className="stagger grid grid-cols-2 gap-3 sm:gap-4 xl:grid-cols-4">
        {stats.map((s) => {
          const Icon = s.icon;
          return (
            <Link key={s.label} to={s.href} className="group">
              <Card className="p-4 transition-transform group-hover:-translate-y-0.5">
                <div className="flex items-center justify-between">
                  <span className={cn("flex h-11 w-11 items-center justify-center rounded-2xl", s.tone)}>
                    <Icon className="h-5 w-5" />
                  </span>
                  <ArrowRight className="h-4 w-4 text-subtle transition-colors group-hover:text-ink" />
                </div>
                <p className="mt-3 text-2xl font-bold text-ink">{s.value}</p>
                <p className="text-xs font-medium text-muted">{s.label}</p>
              </Card>
            </Link>
          );
        })}
      </div>

      <div className="grid gap-6 lg:grid-cols-[1fr_320px]">
        <div className="min-w-0 space-y-6">
          {/* Continue reading */}
          {current ? (
            <Card className="overflow-hidden">
              <div className="flex flex-col gap-5 bg-brand-50 p-5 sm:flex-row sm:items-center">
                <MemberEbookCover ebook={current} priority className="w-28 shrink-0 shadow-card sm:w-32" />
                <div className="min-w-0 flex-1 space-y-3">
                  <Badge variant="info">Lanjutkan membaca</Badge>
                  <div>
                    <h2 className="break-words text-lg font-semibold text-ink">{current.title}</h2>
                    {current.author && <p className="text-xs font-semibold text-muted">{current.author}</p>}
                  </div>
                  <div className="space-y-1.5">
                    <div className="flex justify-between text-xs font-bold text-ink-2">
                      <span>
                        Halaman {current.last_page}
                        {current.total_pages ? ` dari ${current.total_pages}` : ""}
                      </span>
                      <span className="text-brand-700">{ebookProgressPct(current)}%</span>
                    </div>
                    <div className="h-3 w-full overflow-hidden rounded-md border border-line bg-white">
                      <div className="h-full bg-brand-600" style={{ width: `${ebookProgressPct(current)}%` }} />
                    </div>
                  </div>
                  <div className="flex flex-wrap items-center gap-2">
                    <Link
                      to={`/member/baca/${current.id}`}
                      className="inline-flex h-10 items-center gap-2 rounded-xl border border-transparent bg-iris-600 px-4 text-sm font-semibold text-white shadow-card hover:bg-iris-700"
                    >
                      <BookOpen className="h-4 w-4" />
                      Lanjut baca
                    </Link>
                    <button
                      type="button"
                      onClick={() => handleDownloadEbook(current.id)}
                      disabled={downloadingId === current.id}
                      className="inline-flex h-10 items-center gap-2 rounded-xl border border-line bg-white px-4 text-sm font-semibold text-ink shadow-card hover:bg-brand-50 disabled:opacity-50 cursor-pointer"
                    >
                      {downloadingId === current.id ? <Loader2 className="h-4 w-4 animate-spin" /> : <Download className="h-4 w-4" />}
                      Unduh PDF
                    </button>
                  </div>
                </div>
              </div>
            </Card>
          ) : owned.length > 0 ? (
            <Card className="flex items-center gap-4 bg-brand-50 p-5">
              <span className="flex h-11 w-11 shrink-0 items-center justify-center rounded-xl border border-transparent bg-brand-600">
                <Sparkles className="h-5 w-5" />
              </span>
              <div className="min-w-0 flex-1">
                <p className="text-sm font-semibold text-ink">Anda punya {owned.length} ebook yang siap dibaca</p>
                <p className="text-xs font-medium text-muted">Progres baca tersimpan otomatis, lanjutkan kapan saja.</p>
              </div>
              <Link to={`/member/baca/${owned[0].id}`} className="hidden shrink-0 rounded-lg border border-line bg-white px-3 py-2 text-xs font-semibold shadow-card sm:inline-flex">
                Mulai baca
              </Link>
            </Card>
          ) : null}

          {/* My ebooks */}
          <section className="space-y-4">
            <div className="flex items-center justify-between">
              <h2 className="text-lg font-semibold text-ink">Ebook Saya</h2>
              <Link to="/member/ebooks" className="inline-flex items-center gap-1 text-xs font-semibold text-iris-700 hover:underline">
                Lihat semua <ArrowRight className="h-3.5 w-3.5" />
              </Link>
            </div>
            {owned.length === 0 ? (
              <EmptyState
                icon={<BookOpen className="h-5 w-5" />}
                title="Belum ada ebook"
                description="Ebook yang Anda beli akan langsung muncul di sini dan bisa dibaca dari HP maupun laptop."
              />
            ) : (
              <div className="grid grid-cols-2 gap-x-4 gap-y-7 sm:grid-cols-3 xl:grid-cols-4">
                {shelf.map((e) => (
                  <MemberEbookCard key={e.id} ebook={e} />
                ))}
              </div>
            )}
          </section>

          {/* Locked teaser */}
          {locked.length > 0 && (
            <section className="space-y-4">
              <div className="flex items-center justify-between">
                <h2 className="inline-flex items-center gap-2 text-lg font-semibold text-ink">
                  <Lock className="h-4 w-4" /> Koleksi Lainnya
                </h2>
                <Link to="/member/ebooks" className="inline-flex items-center gap-1 text-xs font-semibold text-iris-700 hover:underline">
                  {locked.length} terkunci <ArrowRight className="h-3.5 w-3.5" />
                </Link>
              </div>
              <div className="grid grid-cols-2 gap-x-4 gap-y-7 sm:grid-cols-3 xl:grid-cols-4">
                {locked.slice(0, 4).map((e) => (
                  <MemberEbookCard key={e.id} ebook={e} />
                ))}
              </div>
            </section>
          )}
        </div>

        <aside className="space-y-6">
          <Card className="p-5">
            <div className="mb-3 flex items-center justify-between">
              <h2 className="inline-flex items-center gap-2 text-sm font-semibold text-ink">
                <CalendarClock className="h-4 w-4" /> Jadwal Terdekat
              </h2>
              <Link to="/member/jadwal" className="text-[11px] font-semibold text-iris-700 hover:underline">
                Semua
              </Link>
            </div>
            {upcoming.length === 0 ? (
              <p className="text-xs font-medium text-muted">Tidak ada jadwal sesi atau webinar mendatang.</p>
            ) : (
              <ul className="space-y-2.5">
                {upcoming.map((u) => (
                  <li key={u.id} className="rounded-xl border border-line bg-surface-2 p-3">
                    <p className="break-words text-xs font-semibold text-ink">{u.title}</p>
                    <p className="mt-0.5 text-[11px] font-semibold text-muted">{u.when}</p>
                    <p className="mt-1 font-mono text-[10px] font-semibold text-iris-700">{u.kind}</p>
                  </li>
                ))}
              </ul>
            )}
          </Card>

          <Card className="p-5">
            <div className="mb-3 flex items-center justify-between">
              <h2 className="inline-flex items-center gap-2 text-sm font-semibold text-ink">
                <ShoppingBag className="h-4 w-4" /> Pesanan Terbaru
              </h2>
              <Link to="/member/pesanan" className="text-[11px] font-semibold text-iris-700 hover:underline">
                Semua
              </Link>
            </div>
            {orders.length === 0 ? (
              <p className="text-xs font-medium text-muted">Belum ada pesanan.</p>
            ) : (
              <ul className="divide-y-2 divide-line">
                {orders.slice(0, 4).map((o) => (
                  <li key={o.id} className="flex items-center justify-between gap-3 py-2.5 first:pt-0 last:pb-0">
                    <div className="min-w-0">
                      <p className="break-words text-xs font-semibold text-ink">{o.items[0] ?? o.order_number}</p>
                      <p className="text-[11px] font-semibold text-muted">{formatDateID(o.created_at)}</p>
                    </div>
                    <div className="shrink-0 text-right">
                      <p className="text-xs font-semibold text-ink">{formatIDR(o.total_amount)}</p>
                      <span
                        className={cn(
                          "text-[10px] font-bold uppercase",
                          o.payment_status === "paid" ? "text-brand-700" : "text-warm-700"
                        )}
                      >
                        {o.payment_status === "paid" ? "Lunas" : o.payment_status}
                      </span>
                    </div>
                  </li>
                ))}
              </ul>
            )}
          </Card>

          {activeMemberships.length > 0 && (
            <Card className="bg-iris-50 p-5">
              <h2 className="inline-flex items-center gap-2 text-sm font-semibold text-ink">
                <Crown className="h-4 w-4" /> Membership Aktif
              </h2>
              <ul className="mt-3 space-y-2">
                {activeMemberships.map((m) => (
                  <li key={m.id} className="text-xs font-bold text-ink">
                    {m.product_title}
                    <span className="block text-[11px] font-semibold text-muted">s/d {formatDateID(m.expires_at)}</span>
                  </li>
                ))}
              </ul>
            </Card>
          )}
        </aside>
      </div>
    </div>
  );
}
