import * as React from "react";
import { Link, useNavigate } from "react-router";
import { ArrowLeft, CheckCircle2, Users } from "lucide-react";
import { apiFetch, invalidateQueries } from "@/lib/api";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Card } from "@/components/ui/controls";
import { useToast } from "@/components/ui/custom-toast";

export function AffiliateJoinClient() {
  const navigate = useNavigate();
  const { toast } = useToast();
  const [customCode, setCustomCode] = React.useState("");
  const [loading, setLoading] = React.useState(false);

  async function handleJoin(e: React.FormEvent) {
    e.preventDefault();
    setLoading(true);
    try {
      const res = await apiFetch("/api/affiliate/register", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          referralCode: customCode.trim().toUpperCase() || undefined,
        }),
      });
      const json = await res.json().catch(() => ({ error: "Server sedang bermasalah. Coba lagi." }));
      if (res.status === 401) {
        navigate("/register");
        return;
      }
      if (!res.ok) {
        toast({ type: "error", title: "Pendaftaran gagal", description: json.error });
        return;
      }
      toast({ type: "success", title: "Selamat bergabung sebagai Affiliate Partner!" });
      invalidateQueries("/api/affiliate");
      navigate("/affiliate");
    } catch {
      toast({ type: "error", title: "Koneksi terputus", description: "Silakan coba lagi." });
    } finally {
      setLoading(false);
    }
  }

  return (
    <div className="min-h-screen px-4 py-12 flex items-center justify-center">
      <div className="w-full max-w-md space-y-5">
        <Link
          to="/"
          className="inline-flex items-center gap-1.5 rounded-lg border border-line bg-white px-3 py-1.5 text-xs font-semibold text-ink shadow-card hover:bg-brand-50"
        >
          <ArrowLeft className="h-3.5 w-3.5" />
          Kembali ke Storefront
        </Link>

        <Card className="p-6 sm:p-7 space-y-5">
          <div className="flex items-center gap-3.5">
            <div className="flex h-11 w-11 items-center justify-center rounded-xl border border-transparent bg-iris-600 text-white shadow-card">
              <Users className="h-5 w-5" />
            </div>
            <div>
              <h1 className="text-lg font-semibold text-ink">
                Program Affiliate Partner
              </h1>
              <p className="text-xs font-medium text-muted">
                Dapatkan komisi dari setiap transaksi melalui link referral Anda.
              </p>
            </div>
          </div>

          <ul className="space-y-2.5 rounded-xl border border-line bg-iris-50 p-4 text-xs font-bold text-ink">
            <li className="flex items-center gap-2">
              <CheckCircle2 className="h-4 w-4 text-brand-600 shrink-0" />
              Cookie atribusi 30 hari otomatis pada setiap kunjungan
            </li>
            <li className="flex items-center gap-2">
              <CheckCircle2 className="h-4 w-4 text-brand-600 shrink-0" />
              Dashboard pelacakan klik, konversi, dan saldo real-time
            </li>
            <li className="flex items-center gap-2">
              <CheckCircle2 className="h-4 w-4 text-brand-600 shrink-0" />
              Pencairan komisi langsung ke rekening bank atau e-wallet Anda
            </li>
          </ul>

          <form onSubmit={handleJoin} className="space-y-4">
            <Input
              label="Kode Referral Pilihan (Opsional)"
              value={customCode}
              onChange={(e) =>
                setCustomCode(e.target.value.toUpperCase().replace(/[^A-Z0-9]/g, ""))
              }
              placeholder="Contoh: KREATOR01"
              helperText="Kosongkan untuk generate kode otomatis."
            />
            <Button type="submit" size="lg" className="w-full" isLoading={loading}>
              Aktifkan Akun Affiliate
            </Button>
          </form>
        </Card>
      </div>
    </div>
  );
}
