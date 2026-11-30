import Link from "next/link";
import {
  ArrowRight,
  BookOpen,
  CalendarClock,
  Download,
  ExternalLink,
  KeyRound,
  MapPin,
  PackageCheck,
  Ticket,
  Video,
} from "lucide-react";
import type { AccessItem, OrderAccessData } from "@/lib/order-access-data";
import { formatDateTimeID } from "@/lib/utils";
import { Card } from "@/components/ui/controls";
import { PRODUCT_TYPE_META, ProductTypeIcon } from "@/components/storefront/product-type-meta";

const BTN =
  "inline-flex h-10 items-center justify-center gap-2 rounded-xl border border-line px-4 text-xs font-semibold shadow-card transition-all hover:-translate-y-px hover:shadow-raised";

const SHIPPING_LABEL: Record<string, string> = {
  processing: "Sedang dikemas",
  shipped: "Dalam pengiriman",
  delivered: "Sudah diterima",
};

function EbookAccess({ item }: { item: AccessItem }) {
  if (item.ebooks.length === 0) return null;
  return (
    <div className="space-y-2.5 rounded-xl border border-line bg-brand-50 p-3">
      <p className="flex items-center gap-2 text-xs font-semibold text-ink">
        <BookOpen className="h-4 w-4" /> {item.ebooks.length} ebook siap dibaca di Member Area
      </p>
      <ul className="space-y-0.5 text-xs font-bold text-ink-2">
        {item.ebooks.slice(0, 5).map((e) => (
          <li key={e.id} className="truncate">• {e.title}</li>
        ))}
        {item.ebooks.length > 5 && <li>+{item.ebooks.length - 5} lainnya</li>}
      </ul>
      <p className="text-[11px] font-medium text-muted">
        Masuk atau daftar dengan email pembelian ini. Ebook dibaca langsung di browser dan progresnya tersimpan.
      </p>
      <Link href="/member/ebooks" className={`${BTN} bg-iris-600 text-white hover:bg-iris-700`}>
        Baca Ebook <ArrowRight className="h-4 w-4" />
      </Link>
    </div>
  );
}

function ItemBody({ item, token }: { item: AccessItem; token: string }) {
  const dl = (id: string) => `/api/access/${encodeURIComponent(token)}/download/${id}`;

  switch (item.type) {
    case "digital":
      return (
        <div className="space-y-2">
          <EbookAccess item={item} />
          {item.assets.length === 0 && item.ebooks.length === 0 && (
            <p className="text-xs font-medium text-muted">
              {item.deliveryNote || "File sedang disiapkan kreator. Kami kabari lewat email setelah siap."}
            </p>
          )}
          {item.assets.map((a) =>
            a.kind === "license_key" ? (
              <div key={a.id} className="rounded-xl border border-line bg-canvas p-3">
                <span className="flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wider text-muted">
                  <KeyRound className="h-3.5 w-3.5" /> {a.title}
                </span>
                <span className="mt-1 block font-mono text-sm font-bold break-all text-ink">
                  {a.licenseKey ?? "-"}
                </span>
              </div>
            ) : (
              <a
                key={a.id}
                href={dl(a.id)}
                rel="noopener noreferrer"
                target={a.kind === "external_url" ? "_blank" : undefined}
                className={`${BTN} w-full justify-between bg-white text-ink hover:bg-brand-50`}
              >
                <span className="truncate">{a.title}</span>
                {a.kind === "external_url" ? (
                  <ExternalLink className="h-4 w-4 shrink-0" />
                ) : (
                  <Download className="h-4 w-4 shrink-0" />
                )}
              </a>
            )
          )}
          {item.deliveryNote && item.assets.length > 0 && (
            <p className="text-[11px] font-medium text-muted">{item.deliveryNote}</p>
          )}
        </div>
      );
    case "course":
      return (
        <div className="space-y-2">
          <p className="text-xs font-medium text-muted">
            Masuk atau daftar dengan email pembelian ini untuk mulai belajar dan menyimpan progres.
          </p>
          <Link
            href={item.courseSlug ? `/portal/course/${item.courseSlug}` : "/member"}
            className={`${BTN} bg-iris-600 text-white hover:bg-iris-700`}
          >
            Mulai Belajar <ArrowRight className="h-4 w-4" />
          </Link>
        </div>
      );
    case "appointment":
      return item.booking ? (
        <div className="space-y-2.5">
          <p className="flex items-center gap-2 text-sm font-semibold text-ink">
            <CalendarClock className="h-4 w-4" />
            {new Date(`${item.booking.date}T00:00:00`).toLocaleDateString("id-ID", {
              weekday: "long",
              day: "numeric",
              month: "long",
              year: "numeric",
            })}
            , {item.booking.start}–{item.booking.end} WIB
          </p>
          {item.booking.meetingLink ? (
            <a
              href={item.booking.meetingLink}
              target="_blank"
              rel="noopener noreferrer"
              className={`${BTN} bg-brand-600 text-white hover:bg-brand-700`}
            >
              <Video className="h-4 w-4" /> Link Meeting
            </a>
          ) : (
            <p className="text-xs font-medium text-muted">
              Link meeting akan dikirim kreator sebelum sesi dimulai.
            </p>
          )}
        </div>
      ) : (
        <p className="text-xs font-medium text-muted">Jadwal sedang dikonfirmasi.</p>
      );
    case "event":
      return (
        <div className="space-y-2.5">
          {item.tickets.map((t) => (
            <div
              key={t.code}
              className="flex items-center justify-between gap-3 rounded-xl border border-dashed border-line bg-iris-50 p-3"
            >
              <span className="flex items-center gap-2 text-[11px] font-semibold uppercase tracking-wider text-iris-700">
                <Ticket className="h-4 w-4" /> E-Tiket
              </span>
              <span className="font-mono text-base font-bold tracking-wider text-ink">
                {t.code}
              </span>
            </div>
          ))}
          {item.event?.date && (
            <p className="flex items-center gap-2 text-xs font-bold text-ink">
              <CalendarClock className="h-4 w-4" /> {formatDateTimeID(item.event.date)}
            </p>
          )}
          {item.event?.location && (
            <p className="flex items-center gap-2 text-xs font-bold text-ink">
              <MapPin className="h-4 w-4" /> {item.event.location}
            </p>
          )}
          {item.event?.meetingUrl && (
            <a
              href={item.event.meetingUrl}
              target="_blank"
              rel="noopener noreferrer"
              className={`${BTN} bg-brand-600 text-white hover:bg-brand-700`}
            >
              <Video className="h-4 w-4" /> Gabung Event
            </a>
          )}
        </div>
      );
    case "membership":
      return (
        <div className="space-y-2.5">
          <EbookAccess item={item} />
          {item.membership?.expiresAt && (
            <p className="text-xs font-bold text-ink">
              Aktif sampai {formatDateTimeID(item.membership.expiresAt)}
            </p>
          )}
          {item.membership?.communityLink ? (
            <a
              href={item.membership.communityLink}
              target="_blank"
              rel="noopener noreferrer"
              className={`${BTN} bg-brand-600 text-white hover:bg-brand-700`}
            >
              Masuk Komunitas <ExternalLink className="h-4 w-4" />
            </a>
          ) : (
            <p className="text-xs font-medium text-muted">
              Konten member bisa dibuka lewat Member Area.
            </p>
          )}
        </div>
      );
    case "physical":
      return (
        <div className="space-y-1 text-xs font-medium text-ink-2">
          <p className="flex items-center gap-2 text-sm font-semibold text-ink">
            <PackageCheck className="h-4 w-4" />
            {SHIPPING_LABEL[item.shipping?.status ?? "processing"] ?? "Sedang diproses"}
          </p>
          {item.shipping?.courier && <p>Kurir: {item.shipping.courier}</p>}
          {item.shipping?.tracking && (
            <p>
              No. resi: <span className="font-mono font-semibold">{item.shipping.tracking}</span>
            </p>
          )}
        </div>
      );
    case "donation":
      return (
        <p className="text-xs font-medium text-muted">
          Dukunganmu sudah diterima kreator. Terima kasih banyak!
        </p>
      );
  }
}

export function AccessView({ data, token }: { data: OrderAccessData; token: string }) {
  return (
    <div className="min-h-screen px-4 py-8 sm:py-12 flex justify-center">
      <div className="w-full max-w-lg space-y-4">
        <Card className="p-5 sm:p-7">
          <span className="text-[11px] font-semibold uppercase tracking-wider text-brand-700">
            Akses Produk
          </span>
          <h1 className="mt-1 text-xl sm:text-2xl font-semibold text-ink">
            Halo {data.buyerName.split(" ")[0]}, produkmu siap!
          </h1>
          <p className="mt-1 text-xs font-medium text-muted">
            Pesanan <span className="font-mono font-semibold text-ink">{data.orderNumber}</span>
            {data.paidAt && <> · dibayar {formatDateTimeID(data.paidAt)}</>}
          </p>
        </Card>

        {data.items.map((item) => {
          const meta = PRODUCT_TYPE_META[item.type];
          return (
            <Card key={item.productId} className="p-5 space-y-4">
              <div className="flex items-start gap-3">
                <span
                  className={`flex h-10 w-10 shrink-0 items-center justify-center rounded-xl border border-line shadow-card ${meta.accentBg} ${meta.accentText}`}
                >
                  <ProductTypeIcon type={item.type} className="h-5 w-5" />
                </span>
                <div className="min-w-0">
                  <p className="text-sm font-semibold leading-snug text-ink">{item.title}</p>
                  <p className="text-[11px] font-bold text-muted">{meta.label}</p>
                </div>
              </div>
              <ItemBody item={item} token={token} />
            </Card>
          );
        })}

        <Card className="p-4 text-xs font-medium text-ink-2">
          Mau semua pembelian tersimpan di satu tempat? Daftar dengan email{" "}
          <span className="font-semibold text-ink break-all">{data.buyerEmail}</span>, pesanan ini
          otomatis masuk ke{" "}
          <Link href="/member" className="font-semibold text-iris-700 underline underline-offset-2">
            Member Area
          </Link>
          .
        </Card>
      </div>
    </div>
  );
}
