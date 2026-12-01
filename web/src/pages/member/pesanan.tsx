import { Link } from "react-router";
import { Package, ShoppingBag } from "lucide-react";
import { Badge, Card, EmptyState } from "@/components/ui/controls";
import { formatDateTimeID, formatIDR } from "@/lib/utils";
import { useApi } from "@/lib/api";
import { useDocumentHead } from "@/lib/head";
import { MemberSkeleton } from "@/components/app/skeletons";
import { ErrorState } from "@/components/app/states";
import type { MemberOrder } from "@/lib/member-types";


const STATUS: Record<string, { label: string; variant: "success" | "warning" | "danger" | "neutral" }> = {
  paid: { label: "Lunas", variant: "success" },
  pending: { label: "Menunggu bayar", variant: "warning" },
  expired: { label: "Kedaluwarsa", variant: "danger" },
  cancelled: { label: "Dibatalkan", variant: "danger" },
  refunded: { label: "Refund", variant: "neutral" },
};

export function Component() {
  useDocumentHead({ title: "Riwayat Pesanan · Member Area", noindex: true });
  const { data, error, refetch } = useApi<{ orders: MemberOrder[] }>("/api/member/orders");
  if (!data) return error ? <ErrorState error={error} onRetry={refetch} /> : <MemberSkeleton />;
  const orders = (data.orders ?? []).map((o) => ({ ...o, items: o.items ?? [], total_amount: Number(o.total_amount) }));

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-semibold text-ink">Riwayat Pesanan</h1>
        <p className="mt-1 text-sm font-medium text-muted">50 pesanan terakhir yang terhubung ke akun Anda.</p>
      </div>

      {orders.length === 0 ? (
        <EmptyState
          icon={<ShoppingBag className="h-5 w-5" />}
          title="Belum ada pesanan"
          description="Pesanan yang Anda buat dengan email akun ini akan muncul di sini."
        />
      ) : (
        <div className="space-y-3">
          {orders.map((o) => {
            const st = STATUS[o.payment_status] ?? { label: o.payment_status, variant: "neutral" as const };
            return (
              <Card key={o.id} className="flex flex-col gap-3 p-4 sm:flex-row sm:items-center sm:justify-between sm:p-5">
                <div className="min-w-0 space-y-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="font-mono text-xs font-semibold text-ink">{o.order_number}</span>
                    <Badge variant={st.variant}>{st.label}</Badge>
                  </div>
                  <p className="line-clamp-2 text-sm font-bold text-ink">{o.items.join(", ") || "-"}</p>
                  <p className="text-[11px] font-semibold text-muted">{formatDateTimeID(o.created_at)}</p>
                  {o.shipping_status !== "not_applicable" && (
                    <p className="inline-flex items-center gap-1 text-[11px] font-bold text-ink-2">
                      <Package className="h-3.5 w-3.5 text-iris-700" />
                      {o.shipping_courier ?? "Kurir"} · {o.shipping_tracking_number ?? "Diproses"}
                    </p>
                  )}
                </div>
                <div className="flex shrink-0 items-center justify-between gap-3 sm:flex-col sm:items-end">
                  <p className="text-base font-bold text-ink">{formatIDR(o.total_amount)}</p>
                  {o.payment_status === "pending" && (
                    <Link
                      to={`/orders/${o.order_number}`}
                      className="inline-flex h-8 items-center rounded-lg border border-line bg-warm-100 px-3 text-xs font-semibold shadow-card"
                    >
                      Bayar sekarang
                    </Link>
                  )}
                </div>
              </Card>
            );
          })}
        </div>
      )}
    </div>
  );
}
