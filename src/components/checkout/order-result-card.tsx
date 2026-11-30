import Link from "next/link";
import {
  ArrowRight,
  CheckCircle2,
  Clock,
  ExternalLink,
  Mail,
  Receipt,
  RotateCcw,
  Undo2,
  XCircle,
} from "lucide-react";
import { formatDateTimeID, formatIDR } from "@/lib/utils";
import { Badge, Card } from "@/components/ui/controls";
import { PaymentIllustration, SuccessIllustration } from "@/components/ui/illustrations";
import { PaymentMethodChip } from "@/components/checkout/payment-method-picker";
import type { PaymentMethodCode } from "@/lib/payment-methods";

type ResultKind = "paid" | "failed" | "refunded" | "pending";

const STATUS_LABEL: Record<string, string> = {
  paid: "LUNAS",
  pending: "MENUNGGU",
  expired: "KEDALUWARSA",
  cancelled: "DIBATALKAN",
  refunded: "DIKEMBALIKAN",
};

function kindOf(status: string): ResultKind {
  if (status === "paid") return "paid";
  if (status === "expired" || status === "cancelled") return "failed";
  if (status === "refunded") return "refunded";
  return "pending";
}

const PRIMARY_BTN =
  "inline-flex h-11 flex-1 items-center justify-center gap-2 rounded-xl border border-line px-4 text-sm font-semibold shadow-card transition-all hover:-translate-y-px hover:shadow-raised";

export interface OrderResultCardProps {
  orderNumber: string;
  status: string;
  totalAmount: number;
  buyerName?: string | null;
  buyerEmail?: string | null;
  productTitle?: string | null;
  /** Slug of the main product, used for the "order again" button on failed payments */
  productSlug?: string | null;
  methodCode?: PaymentMethodCode | null;
  methodLabel?: string | null;
  createdAt?: string | null;
  paidAt?: string | null;
  /** Legacy Snap orders only */
  resumeUrl?: string | null;
  /** Signed access page, only passed for the browser that placed the order */
  accessUrl?: string | null;
}

export function OrderResultCard(props: OrderResultCardProps) {
  const kind = kindOf(props.status);
  const isExpired = props.status === "expired";

  const tone = {
    paid: { bg: "bg-brand-600", icon: <CheckCircle2 className="h-8 w-8" />, badge: "success" },
    failed: { bg: "bg-danger-50 text-danger-700", icon: <XCircle className="h-8 w-8" />, badge: "danger" },
    refunded: { bg: "bg-iris-50 text-iris-700", icon: <Undo2 className="h-8 w-8" />, badge: "warning" },
    pending: { bg: "bg-warm-100", icon: <Clock className="h-8 w-8" />, badge: "warning" },
  }[kind] as { bg: string; icon: React.ReactNode; badge: "success" | "danger" | "warning" };

  const title = {
    paid: "Pembayaran Berhasil!",
    failed: isExpired ? "Waktu Pembayaran Habis" : "Pembayaran Gagal",
    refunded: "Dana Sudah Dikembalikan",
    pending: "Menunggu Pembayaran",
  }[kind];

  const subtitle = {
    paid: "Terima kasih! Pembayaran kamu sudah terverifikasi otomatis dan pesanan sedang diproses.",
    failed: isExpired
      ? "Batas waktu pembayaran sudah lewat, jadi kode pembayaran tidak bisa dipakai lagi. Tenang, tidak ada dana yang terpotong."
      : "Transaksi dibatalkan atau ditolak oleh penyedia pembayaran. Tidak ada dana yang terpotong.",
    refunded: "Pembayaran untuk pesanan ini sudah dikembalikan ke metode pembayaran asal.",
    pending: "Pembayaran belum kami terima. Muat ulang halaman ini untuk memeriksa status terbaru.",
  }[kind];

  return (
    <div className="min-h-screen bg-canvas px-4 py-8 sm:py-14 flex justify-center">
      <div className="w-full max-w-lg space-y-4">
        <Card className="p-6 sm:p-8 text-center shadow-raised animate-fade-up">
          {kind === "paid" ? (
            <SuccessIllustration title="Pembayaran berhasil" className="mx-auto h-40 w-auto" />
          ) : kind === "pending" ? (
            <PaymentIllustration title="Menunggu pembayaran" className="mx-auto h-36 w-auto" />
          ) : (
            <div className={`mx-auto flex h-16 w-16 items-center justify-center rounded-2xl ${tone.bg}`}>{tone.icon}</div>
          )}

          <h1 className="mt-5 text-2xl font-semibold text-ink">{title}</h1>
          <p className="mx-auto mt-2 max-w-sm text-sm font-medium leading-relaxed text-muted">
            {subtitle}
          </p>

          {kind === "paid" && (
            <div className="mt-5 flex items-start gap-3 rounded-xl border border-line bg-brand-50 p-3.5 text-left shadow-card">
              <span className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg border border-line bg-white">
                <Mail className="h-4 w-4 text-brand-700" />
              </span>
              <p className="text-xs font-medium leading-relaxed text-ink">
                Akses & bukti pembayaran dikirim ke{" "}
                <span className="font-semibold [overflow-wrap:anywhere]">
                  {props.buyerEmail || "email kamu"}
                </span>
                . Kamu juga bisa membuka produk kapan saja lewat Member Area.
              </p>
            </div>
          )}

          <div className="mt-6 rounded-xl border border-line bg-canvas p-4 text-left space-y-2.5 text-xs shadow-card">
            <div className="flex justify-between gap-3">
              <span className="text-muted font-semibold inline-flex items-center gap-1.5">
                <Receipt className="h-3.5 w-3.5 text-ink" /> Nomor Pesanan
              </span>
              <span className="font-mono font-semibold text-ink">{props.orderNumber}</span>
            </div>
            {props.productTitle && (
              <div className="flex justify-between gap-3">
                <span className="text-muted font-semibold">Produk</span>
                <span className="font-bold text-ink text-right max-w-[230px] truncate">
                  {props.productTitle}
                </span>
              </div>
            )}
            {props.buyerName && (
              <div className="flex justify-between gap-3">
                <span className="text-muted font-semibold">Pembeli</span>
                <span className="font-bold text-ink text-right">{props.buyerName}</span>
              </div>
            )}
            {props.methodLabel && (
              <div className="flex items-center justify-between gap-3">
                <span className="text-muted font-semibold">Metode Bayar</span>
                <span className="inline-flex items-center gap-2 font-semibold text-iris-700 text-right">
                  {props.methodCode && <PaymentMethodChip code={props.methodCode} size="sm" />}
                  <span>{props.methodLabel}</span>
                </span>
              </div>
            )}
            <div className="flex justify-between gap-3">
              <span className="text-muted font-semibold">Total</span>
              <span className="font-semibold text-brand-700">{formatIDR(props.totalAmount)}</span>
            </div>
            <div className="flex justify-between items-center gap-3">
              <span className="text-muted font-semibold">Status</span>
              <Badge variant={tone.badge}>
                {STATUS_LABEL[props.status] ?? props.status.toUpperCase()}
              </Badge>
            </div>
            {(kind === "paid" ? props.paidAt ?? props.createdAt : props.createdAt) && (
              <div className="flex justify-between gap-3">
                <span className="text-muted font-semibold">
                  {kind === "paid" && props.paidAt ? "Dibayar" : "Dibuat"}
                </span>
                <span className="font-medium text-ink">
                  {formatDateTimeID((kind === "paid" ? props.paidAt ?? props.createdAt : props.createdAt)!)}
                </span>
              </div>
            )}
          </div>

          <div className="mt-6 flex flex-col sm:flex-row gap-3">
            {kind === "failed" && (
              <Link
                href={props.productSlug ? `/checkout/${props.productSlug}` : "/"}
                className={`${PRIMARY_BTN} bg-brand-600 text-white hover:bg-brand-700`}
              >
                <RotateCcw className="h-4 w-4" />
                Pesan Ulang
              </Link>
            )}
            {kind === "pending" && props.resumeUrl && (
              <a
                href={props.resumeUrl}
                target="_blank"
                rel="noopener noreferrer"
                className={`${PRIMARY_BTN} bg-brand-600 text-white hover:bg-brand-700`}
              >
                Lanjutkan Bayar
                <ExternalLink className="h-4 w-4" />
              </a>
            )}
            {kind === "paid" && props.accessUrl && (
              <Link
                href={props.accessUrl}
                className={`${PRIMARY_BTN} bg-brand-600 text-white hover:bg-brand-700`}
              >
                Buka Akses Produk
                <ArrowRight className="h-4 w-4" />
              </Link>
            )}
            {kind !== "failed" && (
              <Link
                href="/member"
                className={`${PRIMARY_BTN} ${
                  kind === "paid" && props.accessUrl
                    ? "bg-white text-ink hover:bg-iris-50"
                    : "bg-iris-600 text-white hover:bg-iris-700"
                }`}
              >
                Buka Member Area
                {!(kind === "paid" && props.accessUrl) && <ArrowRight className="h-4 w-4" />}
              </Link>
            )}
          </div>

          <Link
            href="/"
            className="mt-5 inline-block text-xs font-semibold text-ink underline decoration-2 underline-offset-4 hover:text-iris-700"
          >
            Kembali ke Storefront
          </Link>
        </Card>
      </div>
    </div>
  );
}
