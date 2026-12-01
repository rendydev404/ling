import { CalendarClock, ExternalLink, Ticket } from "lucide-react";
import { Badge, Card, EmptyState } from "@/components/ui/controls";
import { formatDateID, formatDateTimeID } from "@/lib/utils";
import { useApi } from "@/lib/api";
import { useDocumentHead } from "@/lib/head";
import { MemberSkeleton } from "@/components/app/skeletons";
import { ErrorState } from "@/components/app/states";
import type { MemberBooking, MemberTicket } from "@/lib/member-types";


const linkCls =
  "inline-flex h-9 shrink-0 items-center gap-1.5 rounded-lg border border-line px-3.5 text-xs font-semibold shadow-card";

export function Component() {
  useDocumentHead({ title: "Jadwal & Tiket · Member Area", noindex: true });
  const { data, error, refetch } = useApi<{ bookings: MemberBooking[]; tickets: MemberTicket[] }>("/api/member/schedule");
  if (!data) return error ? <ErrorState error={error} onRetry={refetch} /> : <MemberSkeleton />;
  const bookings = data.bookings ?? [];
  const tickets = data.tickets ?? [];

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-semibold text-ink">Jadwal & Tiket</h1>
        <p className="mt-1 text-sm font-medium text-muted">Sesi konsultasi 1-on-1 dan e-ticket webinar Anda.</p>
      </div>

      {bookings.length === 0 && tickets.length === 0 ? (
        <EmptyState
          icon={<CalendarClock className="h-5 w-5" />}
          title="Belum ada jadwal atau tiket"
          description="Booking konsultasi 1-on-1 dan e-ticket webinar Anda akan tampil di sini."
        />
      ) : (
        <div className="space-y-4">
          {bookings.map((b) => (
            <Card key={b.id} className="flex flex-col gap-4 p-5 sm:flex-row sm:items-center sm:justify-between">
              <div>
                <div className="flex flex-wrap items-center gap-2">
                  <Badge variant="warning">1-on-1</Badge>
                  <Badge variant={b.status === "confirmed" ? "success" : "neutral"}>{b.status}</Badge>
                </div>
                <h3 className="mt-2 text-sm font-semibold text-ink">{b.product_title}</h3>
                <p className="mt-1 text-xs font-medium text-muted">
                  {formatDateID(b.booking_date)} · {b.start_time} - {b.end_time} WIB
                </p>
              </div>
              {b.meeting_link && b.status === "confirmed" && (
                <a href={b.meeting_link} target="_blank" rel="noopener noreferrer" className={`${linkCls} bg-brand-600 text-white`}>
                  Masuk Ruang Meeting <ExternalLink className="h-3.5 w-3.5" />
                </a>
              )}
            </Card>
          ))}
          {tickets.map((t) => (
            <Card key={t.id} className="flex flex-col gap-4 p-5 sm:flex-row sm:items-center sm:justify-between">
              <div>
                <div className="flex flex-wrap items-center gap-2">
                  <Badge variant="info">
                    <Ticket className="h-3 w-3" /> E-Ticket
                  </Badge>
                  <span className="rounded-md border border-line bg-brand-100 px-2 py-0.5 font-mono text-xs font-semibold text-ink">
                    {t.ticket_code}
                  </span>
                </div>
                <h3 className="mt-2 text-sm font-semibold text-ink">{t.product_title}</h3>
                <p className="mt-1 text-xs font-medium text-muted">
                  {t.event_date ? formatDateTimeID(t.event_date) : "Jadwal terkonfirmasi"} · {t.event_location || "Online"}
                </p>
              </div>
              {t.event_meeting_url && (
                <a href={t.event_meeting_url} target="_blank" rel="noopener noreferrer" className={`${linkCls} bg-iris-600 text-white`}>
                  Link Acara <ExternalLink className="h-3.5 w-3.5" />
                </a>
              )}
            </Card>
          ))}
        </div>
      )}
    </div>
  );
}
