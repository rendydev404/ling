import { isSupabaseServerConfigured } from "@/lib/supabase/server";
import { getAdminSupabaseClient } from "@/lib/supabase/auth";
import { getStoreSettings } from "@/lib/storefront-data";
import { Badge, Card } from "@/components/ui/controls";
import { AffiliateProgramControl } from "@/components/admin/affiliate-program-control";
import { formatDateID, formatIDR, isAffiliateProgramEnabled } from "@/lib/utils";

export const dynamic = "force-dynamic";

export default async function AdminAffiliatesPage() {
  const configured = isSupabaseServerConfigured();
  const [{ settings }, affiliatesData] = await Promise.all([
    getStoreSettings(),
    configured
      ? getAdminSupabaseClient().then((supabase) =>
          supabase
            .from("affiliates")
            .select(
              "id, referral_code, status, total_clicks, total_conversions, total_earned, total_paid_out, created_at"
            )
            .order("total_earned", { ascending: false })
            .limit(100)
        )
      : Promise.resolve({ data: null }),
  ]);

  const affiliateEnabled = isAffiliateProgramEnabled(settings);
  const affiliates = (affiliatesData.data ?? []).map((a) => ({
    ...a,
    total_earned: Number(a.total_earned),
    total_paid_out: Number(a.total_paid_out),
  }));

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-xl sm:text-2xl font-bold text-ink">Program Affiliate</h1>
        <p className="mt-1 text-xs sm:text-sm font-medium text-muted">
          Aktifkan atau nonaktifkan program affiliate publik, pantau konversi referral, dan rekap komisi.
        </p>
      </div>

      {/* On/Off Toggle Card */}
      <AffiliateProgramControl initialEnabled={affiliateEnabled} />

      <Card className="overflow-hidden">
        {affiliates.length === 0 ? (
          <div className="px-5 py-12 text-center text-xs font-semibold text-muted">
            Belum ada partner affiliate terdaftar.
          </div>
        ) : (
          <>
            {/* Mobile Affiliate Cards */}
            <div className="divide-y-2 divide-line md:hidden">
              {affiliates.map((a) => (
                <div key={a.id} className="p-4 space-y-2.5">
                  <div className="flex items-center justify-between gap-2">
                    <span className="rounded-md border border-line bg-brand-100 px-2.5 py-0.5 font-mono text-xs font-bold text-ink shadow-card">
                      {a.referral_code}
                    </span>
                    <Badge variant={a.status === "active" ? "success" : "warning"}>
                      {a.status}
                    </Badge>
                  </div>
                  <div className="grid grid-cols-2 gap-2 text-xs">
                    <div className="rounded-lg border border-line bg-surface-2 p-2">
                      <p className="text-[10px] font-bold uppercase text-muted">Komisi</p>
                      <p className="font-bold text-iris-700">{formatIDR(a.total_earned)}</p>
                    </div>
                    <div className="rounded-lg border border-line bg-surface-2 p-2">
                      <p className="text-[10px] font-bold uppercase text-muted">Klik / Konversi</p>
                      <p className="font-bold text-ink">
                        {a.total_clicks} klik · {a.total_conversions} order
                      </p>
                    </div>
                  </div>
                  <p className="text-[11px] font-medium text-muted">
                    Cair: {formatIDR(a.total_paid_out)} · Gabung {formatDateID(a.created_at)}
                  </p>
                </div>
              ))}
            </div>

            {/* Desktop Table */}
            <div className="hidden md:block overflow-x-auto">
              <table className="w-full text-left text-sm">
                <thead className="border-b border-line bg-iris-50 text-xs font-semibold uppercase tracking-wider text-ink">
                  <tr>
                    <th className="px-5 py-3">Kode Referral</th>
                    <th className="px-5 py-3">Status</th>
                    <th className="px-5 py-3">Klik</th>
                    <th className="px-5 py-3">Konversi</th>
                    <th className="px-5 py-3">Total Komisi</th>
                    <th className="px-5 py-3">Sudah Dibayar</th>
                    <th className="px-5 py-3">Bergabung</th>
                  </tr>
                </thead>
                <tbody className="divide-y-2 divide-line">
                  {affiliates.map((a) => (
                    <tr key={a.id} className="hover:bg-brand-50/50">
                      <td className="px-5 py-3.5 font-mono text-xs font-semibold text-ink">
                        <span className="rounded-md border border-line bg-brand-100 px-2 py-0.5 shadow-card">
                          {a.referral_code}
                        </span>
                      </td>
                      <td className="px-5 py-3.5">
                        <Badge variant={a.status === "active" ? "success" : "warning"}>
                          {a.status}
                        </Badge>
                      </td>
                      <td className="px-5 py-3.5 text-xs font-semibold text-ink-2">
                        {a.total_clicks}
                      </td>
                      <td className="px-5 py-3.5 text-xs font-semibold text-ink">
                        {a.total_conversions}
                      </td>
                      <td className="px-5 py-3.5 text-xs font-semibold text-iris-700">
                        {formatIDR(a.total_earned)}
                      </td>
                      <td className="px-5 py-3.5 text-xs font-semibold text-ink-2">
                        {formatIDR(a.total_paid_out)}
                      </td>
                      <td className="px-5 py-3.5 text-xs font-medium text-muted">
                        {formatDateID(a.created_at)}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </>
        )}
      </Card>
    </div>
  );
}
