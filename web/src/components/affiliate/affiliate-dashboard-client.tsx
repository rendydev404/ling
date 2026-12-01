import * as React from "react";
import { Link } from "react-router";
import {
  ArrowLeft,
  Banknote,
  Copy,
  Link2,
  MousePointerClick,
  ShoppingCart,
  Wallet,
} from "lucide-react";
import { apiFetch } from "@/lib/api";
import type { Affiliate, Product } from "@/types/database";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Badge, Card } from "@/components/ui/controls";
import { CustomModal } from "@/components/ui/custom-modal";
import { useToast } from "@/components/ui/custom-toast";
import { formatIDR } from "@/lib/utils";

export function AffiliateDashboardClient({
  affiliate,
  products,
  isDemoMode,
}: {
  affiliate: Affiliate;
  products: Product[];
  isDemoMode: boolean;
}) {
  const { toast } = useToast();
  const [payoutOpen, setPayoutOpen] = React.useState(false);
  const [amount, setAmount] = React.useState("");
  const [bankName, setBankName] = React.useState("BCA");
  const [accountNumber, setAccountNumber] = React.useState("");
  const [accountHolder, setAccountHolder] = React.useState("");
  const [submitting, setSubmitting] = React.useState(false);

  const availableBalance = Math.max(
    0,
    Number(affiliate.total_earned) - Number(affiliate.total_paid_out)
  );
  const origin = typeof window !== "undefined" ? window.location.origin : "http://localhost:3000";

  async function copyLink(path: string) {
    const full = `${origin}${path}?ref=${affiliate.referral_code}`;
    try {
      await navigator.clipboard.writeText(full);
      toast({ type: "success", title: "Link referral disalin", description: full });
    } catch {
      toast({ type: "info", title: full });
    }
  }

  async function handleRequestPayout() {
    const numAmount = Number(amount);
    if (!numAmount || numAmount < 50000 || numAmount > availableBalance) {
      toast({
        type: "error",
        title: "Nominal pencairan tidak valid",
        description: `Minimal Rp50.000 dan maksimal ${formatIDR(availableBalance)}`,
      });
      return;
    }

    if (isDemoMode) {
      setPayoutOpen(false);
      return;
    }

    setSubmitting(true);
    try {
      const res = await apiFetch("/api/affiliate/payout", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          amount: numAmount,
          bank_name: bankName,
          bank_account_number: accountNumber,
          bank_account_holder: accountHolder,
        }),
      });
      const json = await res.json();
      if (!res.ok) {
        toast({ type: "error", title: "Gagal mengajukan pencairan", description: json.error });
        return;
      }
      setPayoutOpen(false);
      toast({ type: "success", title: "Permintaan pencairan berhasil dikirim ke Owner" });
    } finally {
      setSubmitting(false);
    }
  }

  const affiliateProducts = products.filter((p) => p.affiliate_enabled);

  return (
    <div className="min-h-screen text-ink">
      <header className="sticky top-0 z-20 border-b border-line bg-white">
        <div className="mx-auto flex h-14 max-w-5xl items-center justify-between px-4">
          <Link
            to="/"
            className="inline-flex items-center gap-1.5 rounded-lg border border-line bg-white px-2.5 py-1 text-xs font-semibold text-ink shadow-card hover:bg-brand-50"
          >
            <ArrowLeft className="h-4 w-4" />
            Storefront
          </Link>
          <div className="flex items-center gap-2.5">
            <Badge variant="success">Kode: {affiliate.referral_code}</Badge>
            <Link
              to="/member"
              className="rounded-lg border border-transparent bg-iris-600 px-3 py-1 text-xs font-semibold text-white shadow-card hover:bg-iris-700"
            >
              Member Area
            </Link>
          </div>
        </div>
      </header>

      <main className="mx-auto max-w-5xl px-4 py-8 space-y-6">
        <div className="flex flex-col sm:flex-row sm:items-center sm:justify-between gap-4">
          <div>
            <h1 className="text-2xl font-semibold text-ink">Dashboard Affiliate Partner</h1>
            <p className="mt-1 text-sm font-medium text-muted">
              Bagikan tautan referral Anda dan dapatkan komisi otomatis setiap penjualan lunas.
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2.5">
            <Button variant="outline" onClick={() => copyLink("/")}>
              <Link2 className="h-4 w-4" />
              Salin Link Bio Referral
            </Button>
            <Button variant="secondary" onClick={() => setPayoutOpen(true)}>
              <Wallet className="h-4 w-4" />
              Ajukan Pencairan
            </Button>
          </div>
        </div>

        {/* KPI Grid */}
        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
          <Card className="p-5">
            <div className="flex items-center justify-between text-xs font-semibold uppercase tracking-wider text-ink-2">
              <span>Saldo Tersedia</span>
              <span className="flex h-8 w-8 items-center justify-center rounded-lg border border-transparent bg-brand-600 text-white shadow-card">
                <Wallet className="h-4 w-4" />
              </span>
            </div>
            <p className="mt-3 text-2xl font-semibold text-brand-700">
              {formatIDR(availableBalance)}
            </p>
          </Card>
          <Card className="p-5">
            <div className="flex items-center justify-between text-xs font-semibold uppercase tracking-wider text-ink-2">
              <span>Total Komisi Diraih</span>
              <span className="flex h-8 w-8 items-center justify-center rounded-lg border border-line bg-iris-100 text-ink shadow-card">
                <Banknote className="h-4 w-4" />
              </span>
            </div>
            <p className="mt-3 text-2xl font-semibold text-ink">
              {formatIDR(Number(affiliate.total_earned))}
            </p>
          </Card>
          <Card className="p-5">
            <div className="flex items-center justify-between text-xs font-semibold uppercase tracking-wider text-ink-2">
              <span>Total Konversi</span>
              <span className="flex h-8 w-8 items-center justify-center rounded-lg border border-line bg-warm-100 text-ink shadow-card">
                <ShoppingCart className="h-4 w-4" />
              </span>
            </div>
            <p className="mt-3 text-2xl font-semibold text-ink">
              {affiliate.total_conversions} Order
            </p>
          </Card>
          <Card className="p-5">
            <div className="flex items-center justify-between text-xs font-semibold uppercase tracking-wider text-ink-2">
              <span>Total Klik Link</span>
              <span className="flex h-8 w-8 items-center justify-center rounded-lg border border-transparent bg-iris-600 text-white shadow-card">
                <MousePointerClick className="h-4 w-4" />
              </span>
            </div>
            <p className="mt-3 text-2xl font-semibold text-ink">
              {affiliate.total_clicks} Klik
            </p>
          </Card>
        </div>

        {/* Promotable Products */}
        <Card className="overflow-hidden">
          <div className="border-b border-line bg-iris-50 px-6 py-4">
            <h2 className="text-sm font-semibold uppercase tracking-wider text-ink">
              Katalog Produk Ber-Komisi Affiliate
            </h2>
            <p className="text-xs font-medium text-ink-2">
              Klik tombol salin untuk mendapatkan link produk dengan cookie atribusi 30 hari.
            </p>
          </div>
          <div className="divide-y-2 divide-line">
            {affiliateProducts.length === 0 ? (
              <div className="px-6 py-12 text-center text-xs font-semibold text-muted">
                Belum ada produk ber-komisi affiliate yang aktif saat ini.
              </div>
            ) : (
              affiliateProducts.map((p) => {
                const estCommission = Math.floor(
                  (Number(p.price) * Number(p.affiliate_commission_pct)) / 100
                );
                return (
                  <div
                    key={p.id}
                    className="flex flex-col sm:flex-row sm:items-center sm:justify-between gap-3 px-6 py-4 hover:bg-brand-50/50"
                  >
                    <div className="min-w-0">
                      <p className="text-sm font-semibold text-ink">{p.title}</p>
                      <p className="mt-0.5 text-xs font-medium text-muted">
                        Harga {formatIDR(p.price)} · Komisi{" "}
                        <span className="font-semibold text-iris-700">
                          {p.affiliate_commission_pct}% ({formatIDR(estCommission)}/penjualan)
                        </span>
                      </p>
                    </div>
                    <Button
                      variant="primary"
                      size="sm"
                      onClick={() => copyLink(`/p/${p.slug}`)}
                    >
                      <Copy className="h-3.5 w-3.5" />
                      Salin Link Produk
                    </Button>
                  </div>
                );
              })
            )}
          </div>
        </Card>
      </main>

      <CustomModal
        open={payoutOpen}
        onClose={() => setPayoutOpen(false)}
        title="Ajukan Pencairan Komisi (Payout)"
        description={`Saldo tersedia: ${formatIDR(availableBalance)}`}
        footer={
          <>
            <Button variant="outline" size="sm" onClick={() => setPayoutOpen(false)}>
              Batal
            </Button>
            <Button size="sm" onClick={handleRequestPayout} isLoading={submitting}>
              Kirim Permintaan
            </Button>
          </>
        }
      >
        <div className="space-y-4">
          <Input
            label="Nominal Pencairan (IDR)"
            type="number"
            value={amount}
            onChange={(e) => setAmount(e.target.value)}
            placeholder="Minimal 50000"
          />
          <Input
            label="Nama Bank / E-Wallet"
            value={bankName}
            onChange={(e) => setBankName(e.target.value)}
            placeholder="BCA / Mandiri / GoPay / DANA"
          />
          <Input
            label="Nomor Rekening / Nomor HP"
            value={accountNumber}
            onChange={(e) => setAccountNumber(e.target.value)}
          />
          <Input
            label="Nama Pemilik Rekening"
            value={accountHolder}
            onChange={(e) => setAccountHolder(e.target.value)}
          />
        </div>
      </CustomModal>
    </div>
  );
}
