import * as React from "react";
import { Banknote, Eye, MousePointerClick, TrendingUp } from "lucide-react";
import { formatIDR } from "@/lib/utils";
import { Card } from "@/components/ui/controls";
import { useApi } from "@/lib/api";
import type { AdminAnalyticsData } from "@/lib/api-types";
import { useDocumentHead } from "@/lib/head";
import { AdminSkeleton } from "@/components/app/skeletons";
import { ErrorState } from "@/components/app/states";

const DAY_LABELS = ["Min", "Sen", "Sel", "Rab", "Kam", "Jum", "Sab"];

function toLocalDateKey(isoOrDate: Date | string): string {
  const d = typeof isoOrDate === "string" ? new Date(isoOrDate) : isoOrDate;
  const year = d.getFullYear();
  const month = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  return `${year}-${month}-${day}`;
}

/** Last 7 local days with revenue, from pre-bucketed `daily` or raw paid rows. */
export function buildLast7Days(data: Pick<AdminAnalyticsData, "daily" | "paidRows">, now = new Date()) {
  const last7Days: Array<{ key: string; label: string; revenue: number }> = [];
  for (let i = 6; i >= 0; i--) {
    const dayDate = new Date(now.getFullYear(), now.getMonth(), now.getDate() - i);
    last7Days.push({ key: toLocalDateKey(dayDate), label: DAY_LABELS[dayDate.getDay()], revenue: 0 });
  }
  const dayMap = new Map(last7Days.map((d) => [d.key, d]));
  if (data.daily?.length) {
    for (const row of data.daily) {
      const bucket = dayMap.get(row.date.slice(0, 10));
      if (bucket) bucket.revenue += Number(row.revenue || 0);
    }
  } else {
    for (const row of data.paidRows ?? []) {
      const ts = row.paid_at || row.created_at;
      if (!ts) continue;
      const bucket = dayMap.get(toLocalDateKey(ts));
      if (bucket) bucket.revenue += Number(row.total_amount || 0);
    }
  }
  return last7Days;
}

export function Component() {
  useDocumentHead({ title: "Analitik Toko · Admin", noindex: true });
  const { data, error, refetch } = useApi<AdminAnalyticsData>("/api/admin/analytics");
  const last7Days = React.useMemo(
    () => (data ? (data.last7Days?.length ? data.last7Days : buildLast7Days(data)) : []),
    [data]
  );
  if (!data) return error ? <ErrorState error={error} onRetry={refetch} /> : <AdminSkeleton />;

  const pageViews = Number(data.pageViews ?? 0);
  const linkClicks = Number(data.linkClicks ?? 0);
  const paidOrders = Number(data.paidOrders ?? 0);
  const grossRevenue = Number(data.grossRevenue ?? 0);

  const conversionRate = pageViews > 0 ? ((paidOrders / pageViews) * 100).toFixed(2) : "0.00";
  const maxDayRev = Math.max(...last7Days.map((d) => d.revenue), 1);

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-semibold text-ink">Analitik & Konversi</h1>
        <p className="mt-1 text-sm font-medium text-muted">
          Pantau trafik bio, klik blok, rasio konversi, dan tren omzet toko secara real-time.
        </p>
      </div>

      <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
        <Card className="p-5">
          <div className="flex items-center justify-between text-xs font-semibold uppercase tracking-wider text-ink-2">
            <span>Gross Revenue</span>
            <span className="flex h-8 w-8 items-center justify-center rounded-lg border border-transparent bg-brand-600 text-white shadow-card">
              <Banknote className="h-4 w-4" />
            </span>
          </div>
          <p className="mt-3 text-2xl font-semibold text-ink">
            {formatIDR(grossRevenue)}
          </p>
        </Card>
        <Card className="p-5">
          <div className="flex items-center justify-between text-xs font-semibold uppercase tracking-wider text-ink-2">
            <span>Page Views</span>
            <span className="flex h-8 w-8 items-center justify-center rounded-lg border border-line bg-iris-100 text-ink shadow-card">
              <Eye className="h-4 w-4" />
            </span>
          </div>
          <p className="mt-3 text-2xl font-semibold text-ink">
            {pageViews.toLocaleString("id-ID")}
          </p>
        </Card>
        <Card className="p-5">
          <div className="flex items-center justify-between text-xs font-semibold uppercase tracking-wider text-ink-2">
            <span>Total Klik Link</span>
            <span className="flex h-8 w-8 items-center justify-center rounded-lg border border-line bg-brand-100 text-ink shadow-card">
              <MousePointerClick className="h-4 w-4" />
            </span>
          </div>
          <p className="mt-3 text-2xl font-semibold text-ink">
            {linkClicks.toLocaleString("id-ID")}
          </p>
        </Card>
        <Card className="p-5">
          <div className="flex items-center justify-between text-xs font-semibold uppercase tracking-wider text-ink-2">
            <span>Conversion Rate</span>
            <span className="flex h-8 w-8 items-center justify-center rounded-lg border border-transparent bg-iris-600 text-white shadow-card">
              <TrendingUp className="h-4 w-4" />
            </span>
          </div>
          <p className="mt-3 text-2xl font-semibold text-iris-700">{conversionRate}%</p>
        </Card>
      </div>

      {/* Neobrutalist Bar Revenue Chart */}
      <Card className="p-6">
        <h2 className="text-sm font-semibold uppercase tracking-wider text-ink mb-1">
          Tren Omzet 7 Hari Terakhir
        </h2>
        <p className="text-xs font-medium text-muted mb-6">
          Visualisasi performa harian berdasarkan pesanan berstatus lunas dari database.
        </p>

        <div className="grid grid-cols-7 gap-3 items-end h-52 pt-4">
          {last7Days.map((d, idx) => {
            const pct = d.revenue > 0 ? Math.max(10, Math.round((d.revenue / maxDayRev) * 100)) : 4;
            const barColor = idx % 2 === 0 ? "bg-brand-600" : "bg-iris-600";
            return (
              <div key={d.key} className="flex flex-col items-center gap-2 h-full justify-end">
                <span className="text-[10px] font-semibold text-ink">
                  {d.revenue >= 1000 ? `${Math.round(d.revenue / 1000)}k` : formatIDR(d.revenue)}
                </span>
                <div className="w-full max-w-[44px] h-36 flex items-end rounded-lg border border-line bg-canvas overflow-hidden p-0.5">
                  <div
                    className={`w-full ${barColor} rounded-xs border border-line transition-all`}
                    style={{ height: `${pct}%` }}
                  />
                </div>
                <span className="text-xs font-semibold text-ink">{d.label}</span>
              </div>
            );
          })}
        </div>
      </Card>
    </div>
  );
}
