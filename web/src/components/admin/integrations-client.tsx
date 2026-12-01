import * as React from "react";
import { Copy, CreditCard, Plus, Radio, Save, Send, ShieldCheck, Trash2 } from "lucide-react";
import { apiFetch } from "@/lib/api";
import type { ChannelState, MidtransConfigSummary } from "@/lib/api-types";
import { PAYMENT_METHODS, type PaymentMethodCode } from "@/lib/payment-methods";
import { PaymentMethodChip } from "@/components/checkout/payment-method-picker";
import type { OutboundWebhook, StoreSettings } from "@/types/database";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Badge, Card } from "@/components/ui/controls";
import { CustomConfirmDialog, CustomModal } from "@/components/ui/custom-modal";
import { useToast } from "@/components/ui/custom-toast";

export function IntegrationsClient({
  initialSettings,
  initialWebhooks,
  isDemoMode,
  midtransConfig,
  configuredMethods,
  initialChannels,
  initialDetectedAt,
}: {
  initialSettings: StoreSettings;
  initialWebhooks: OutboundWebhook[];
  isDemoMode: boolean;
  midtransConfig: MidtransConfigSummary;
  configuredMethods: PaymentMethodCode[];
  initialChannels: Partial<Record<PaymentMethodCode, ChannelState>>;
  initialDetectedAt: string | null;
}) {
  const { toast } = useToast();
  const [channels, setChannels] = React.useState(initialChannels);
  const [detectedAt, setDetectedAt] = React.useState(initialDetectedAt);
  const [detecting, setDetecting] = React.useState(false);

  async function detectChannels() {
    setDetecting(true);
    try {
      const res = await apiFetch("/api/admin/payment-methods/detect", { method: "POST" });
      const json = await res.json();
      if (!res.ok) {
        toast({ type: "error", title: "Deteksi gagal", description: json.error });
        return;
      }
      setChannels(json.channels ?? {});
      setDetectedAt(json.detectedAt ?? null);
      toast({ type: "success", title: "Metode pembayaran aktif diperbarui" });
    } catch {
      toast({ type: "error", title: "Deteksi gagal", description: "Koneksi terputus." });
    } finally {
      setDetecting(false);
    }
  }
  const [settings, setSettings] = React.useState(initialSettings);
  const [webhooks, setWebhooks] = React.useState(initialWebhooks);
  const [savingPixels, setSavingPixels] = React.useState(false);

  const [modalOpen, setModalOpen] = React.useState(false);
  const [whName, setWhName] = React.useState("");
  const [whUrl, setWhUrl] = React.useState("");
  const [whSecret, setWhSecret] = React.useState("whsec_ling_secret");
  const [deleteTarget, setDeleteTarget] = React.useState<OutboundWebhook | null>(null);

  async function savePixels() {
    if (isDemoMode) return;
    setSavingPixels(true);
    try {
      const res = await apiFetch("/api/admin/settings", {
        method: "PUT",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(settings),
      });
      if (!res.ok) {
        toast({ type: "error", title: "Gagal menyimpan konfigurasi pixel" });
        return;
      }
      toast({ type: "success", title: "Marketing Pixels & SEO disimpan" });
    } finally {
      setSavingPixels(false);
    }
  }

  async function handleAddWebhook() {
    if (!whName.trim() || !whUrl.trim()) {
      toast({ type: "error", title: "Nama dan Target URL wajib diisi" });
      return;
    }
    if (isDemoMode) return;

    const res = await apiFetch("/api/admin/webhooks", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        name: whName.trim(),
        target_url: whUrl.trim(),
        secret_key: whSecret.trim() || "whsec_ling",
        events: ["order.paid", "order.expired"],
      }),
    });
    const json = await res.json();
    if (!res.ok) {
      toast({ type: "error", title: "Gagal menambah webhook", description: json.error });
      return;
    }
    setWebhooks((prev) => [json.webhook as OutboundWebhook, ...prev]);
    setModalOpen(false);
    setWhName("");
    setWhUrl("");
    toast({ type: "success", title: "Outbound Webhook ditambahkan" });
  }

  async function testWebhook(wh: OutboundWebhook) {
    const res = await apiFetch("/api/admin/webhooks/test", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ targetUrl: wh.target_url, secretKey: wh.secret_key }),
    });
    const json = await res.json();
    if (json.ok) {
      toast({
        type: "success",
        title: `Test Webhook sukses (HTTP ${json.status})`,
      });
    } else {
      toast({
        type: "error",
        title: "Test Webhook gagal",
        description: json.error || `HTTP ${json.status ?? "ERR"}`,
      });
    }
  }

  async function confirmDelete() {
    if (!deleteTarget) return;
    if (!isDemoMode) {
      await apiFetch(`/api/admin/webhooks?id=${encodeURIComponent(deleteTarget.id)}`, {
        method: "DELETE",
      });
    }
    setWebhooks((prev) => prev.filter((w) => w.id !== deleteTarget.id));
    setDeleteTarget(null);
    toast({ type: "success", title: "Webhook dihapus" });
  }

  function copyWebhookUrl() {
    navigator.clipboard.writeText(midtransConfig.webhookUrl);
    toast({
      type: "success",
      title: "URL Webhook Midtrans disalin",
      description: midtransConfig.webhookUrl,
    });
  }

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-semibold text-ink">
          Integrasi Pembayaran, Pixel & Webhooks
        </h1>
        <p className="mt-1 text-sm font-medium text-muted">
          Pantau koneksi Midtrans Payment Gateway, hubungkan Meta/TikTok/GA4 Pixel, serta kelola Outbound Webhooks otomatis.
        </p>
      </div>

      {/* Midtrans Payment Gateway Status Card */}
      <Card className="p-6 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-3">
            <div className="flex h-11 w-11 items-center justify-center rounded-xl border border-transparent bg-brand-600 text-white shadow-card">
              <CreditCard className="h-5 w-5" />
            </div>
            <div>
              <div className="flex items-center gap-2">
                <h2 className="text-sm font-semibold text-ink">Midtrans Payment Gateway</h2>
                <Badge variant={midtransConfig.isConfigured ? "success" : "warning"}>
                  {!midtransConfig.isConfigured
                    ? "BELUM DIKONFIGURASI"
                    : midtransConfig.isProduction
                      ? "PRODUCTION LIVE"
                      : "SANDBOX"}
                </Badge>
              </div>
              <p className="text-xs font-medium text-muted">
                QRIS, Virtual Account & E-Wallet via Midtrans Core API (UI pembayaran sendiri) + verifikasi SHA-512 Signature Key.
              </p>
            </div>
          </div>
          {midtransConfig.merchantId && (
            <span className="rounded-lg border border-line bg-iris-50 px-3 py-1.5 font-mono text-xs font-semibold text-ink shadow-card">
              MID: {midtransConfig.merchantId}
            </span>
          )}
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-3 gap-3 text-xs">
          <div className="rounded-xl border border-line bg-canvas p-3 shadow-card">
            <span className="font-bold uppercase tracking-wider text-muted">Client Key</span>
            <p className="mt-1 font-mono font-semibold text-ink break-all">
              {midtransConfig.clientKeyMasked ?? "Belum diatur"}
            </p>
          </div>
          <div className="rounded-xl border border-line bg-canvas p-3 shadow-card">
            <span className="font-bold uppercase tracking-wider text-muted">Server Key</span>
            <p className="mt-1 font-mono font-semibold text-ink break-all">
              {midtransConfig.serverKeyMasked ?? "Belum diatur"}
            </p>
          </div>
          <div className="rounded-xl border border-line bg-canvas p-3 shadow-card">
            <span className="font-bold uppercase tracking-wider text-muted">
              Signature Secret Key
            </span>
            <p className="mt-1 font-mono font-semibold text-ink break-all">
              {midtransConfig.signatureKeyMasked ?? "Mengikuti Server Key"}
            </p>
          </div>
        </div>

        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3 rounded-xl border border-line bg-brand-100 p-3.5 text-xs shadow-card">
          <div className="min-w-0">
            <div className="flex items-center gap-1.5 font-semibold text-ink">
              <ShieldCheck className="h-4 w-4 shrink-0" />
              <span>Payment Notification URL (Midtrans Dashboard &rarr; Settings &rarr; Configuration)</span>
            </div>
            <p className="mt-1 font-mono font-semibold text-ink break-all">
              {midtransConfig.webhookUrl}
            </p>
          </div>
          <Button type="button" variant="secondary" size="sm" onClick={copyWebhookUrl}>
            <Copy className="h-3.5 w-3.5" />
            Salin URL
          </Button>
        </div>

        <div className="space-y-3 border-t border-line pt-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div>
              <h3 className="text-xs font-semibold uppercase tracking-wider text-ink">
                Metode Pembayaran Aktif (Deteksi Otomatis)
              </h3>
              <p className="text-[11px] font-medium text-muted">
                {detectedAt
                  ? `Terakhir dicek ${new Date(detectedAt).toLocaleString("id-ID")}. Metode nonaktif otomatis disembunyikan dari checkout.`
                  : "Belum pernah dicek. Pengecekan berjalan otomatis saat checkout pertama dibuka."}
              </p>
            </div>
            <Button
              type="button"
              variant="secondary"
              size="sm"
              onClick={detectChannels}
              isLoading={detecting}
              disabled={!midtransConfig.isConfigured || isDemoMode}
            >
              <Radio className="h-3.5 w-3.5" />
              Cek Ulang
            </Button>
          </div>
          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-2.5">
            {configuredMethods.map((code) => {
              const state = channels[code];
              return (
                <div
                  key={code}
                  title={state?.reason}
                  className="flex items-center justify-between gap-2.5 rounded-xl border border-line bg-white px-3 py-2.5 shadow-card"
                >
                  <div className="flex items-center gap-2.5 min-w-0">
                    <PaymentMethodChip code={code} size="sm" />
                    <span className="min-w-0 break-words text-xs font-semibold leading-snug text-ink">
                      {PAYMENT_METHODS[code].label}
                    </span>
                  </div>
                  <Badge variant={state ? (state.active ? "success" : "danger") : "warning"}>
                    {state ? (state.active ? "AKTIF" : "NONAKTIF") : "BELUM DICEK"}
                  </Badge>
                </div>
              );
            })}
          </div>
          <p className="text-[11px] font-medium text-muted">
            Midtrans tidak menyediakan API daftar channel, jadi pengecekan memakai transaksi uji Rp10.000
            berawalan PROBE- yang langsung dibatalkan (tidak ada dana terpotong).
          </p>
        </div>
      </Card>

      {/* Pixels & SEO Card */}
      <Card className="p-6 space-y-5">
        <div className="flex items-center justify-between">
          <div>
            <h2 className="text-sm font-semibold text-ink">Tracking Pixels & SEO Meta</h2>
            <p className="text-xs font-medium text-muted">
              Script pelacakan otomatis diinjeksi ke halaman bio dan produk.
            </p>
          </div>
          <Button size="sm" onClick={savePixels} isLoading={savingPixels}>
            <Save className="h-3.5 w-3.5" />
            Simpan Pixel
          </Button>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
          <Input
            label="Meta Pixel ID (Facebook / IG)"
            value={settings.pixels_config.metaPixelId}
            onChange={(e) =>
              setSettings({
                ...settings,
                pixels_config: { ...settings.pixels_config, metaPixelId: e.target.value },
              })
            }
            placeholder="123456789012345"
          />
          <Input
            label="TikTok Pixel ID"
            value={settings.pixels_config.tiktokPixelId}
            onChange={(e) =>
              setSettings({
                ...settings,
                pixels_config: { ...settings.pixels_config, tiktokPixelId: e.target.value },
              })
            }
            placeholder="C9XXXXXXXXXXXX"
          />
          <Input
            label="Google Analytics 4 (GA4 ID)"
            value={settings.pixels_config.ga4MeasurementId}
            onChange={(e) =>
              setSettings({
                ...settings,
                pixels_config: { ...settings.pixels_config, ga4MeasurementId: e.target.value },
              })
            }
            placeholder="G-XXXXXXXXXX"
          />
        </div>
      </Card>

      {/* Outbound Webhooks */}
      <Card className="p-6 space-y-4">
        <div className="flex items-center justify-between">
          <div>
            <h2 className="text-sm font-semibold text-ink">
              Outbound Webhooks (CRM & WhatsApp Automation)
            </h2>
            <p className="text-xs font-medium text-muted">
              Payload ditandatangani dengan header <code>X-Ling-Signature</code> (HMAC-SHA256).
            </p>
          </div>
          <Button variant="secondary" size="sm" onClick={() => setModalOpen(true)}>
            <Plus className="h-3.5 w-3.5" />
            Tambah Webhook
          </Button>
        </div>

        <div className="space-y-3">
          {webhooks.length === 0 ? (
            <div className="rounded-xl border border-dashed border-line bg-canvas p-6 text-center text-xs font-semibold text-muted">
              Belum ada Outbound Webhook terdaftar.
            </div>
          ) : (
            webhooks.map((wh) => (
              <div
                key={wh.id}
                className="flex flex-col sm:flex-row sm:items-center sm:justify-between gap-3 rounded-xl border border-line bg-canvas p-4 shadow-card"
              >
                <div className="min-w-0">
                  <div className="flex items-center gap-2">
                    <Radio className="h-4 w-4 text-iris-700" />
                    <p className="text-sm font-semibold text-ink">{wh.name}</p>
                    <Badge variant="success">Aktif</Badge>
                  </div>
                  <p className="mt-1 font-mono text-xs font-medium text-muted break-all">
                    {wh.target_url}
                  </p>
                </div>
                <div className="flex items-center gap-2 shrink-0">
                  <Button variant="outline" size="sm" onClick={() => testWebhook(wh)}>
                    <Send className="h-3.5 w-3.5" />
                    Test
                  </Button>
                  <button
                    type="button"
                    onClick={() => setDeleteTarget(wh)}
                    className="flex h-8 w-8 items-center justify-center rounded-lg border border-line bg-danger-100 text-ink shadow-card hover:bg-danger-700 hover:text-white cursor-pointer"
                    aria-label="Hapus webhook"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>
              </div>
            ))
          )}
        </div>
      </Card>

      <CustomModal
        open={modalOpen}
        onClose={() => setModalOpen(false)}
        title="Tambah Outbound Webhook"
        footer={
          <>
            <Button variant="outline" size="sm" onClick={() => setModalOpen(false)}>
              Batal
            </Button>
            <Button size="sm" onClick={handleAddWebhook}>
              Simpan Webhook
            </Button>
          </>
        }
      >
        <div className="space-y-4">
          <Input
            label="Nama Integrasi"
            value={whName}
            onChange={(e) => setWhName(e.target.value)}
            placeholder="Contoh: StarSender WhatsApp / KIRIM.EMAIL / n8n"
          />
          <Input
            label="Endpoint URL (POST)"
            value={whUrl}
            onChange={(e) => setWhUrl(e.target.value)}
            placeholder="https://hook.example.com/order-paid"
          />
          <Input
            label="Signing Secret (HMAC-SHA256)"
            value={whSecret}
            onChange={(e) => setWhSecret(e.target.value)}
          />
        </div>
      </CustomModal>

      <CustomConfirmDialog
        open={Boolean(deleteTarget)}
        onClose={() => setDeleteTarget(null)}
        onConfirm={confirmDelete}
        title="Hapus Outbound Webhook?"
        description={`Webhook "${deleteTarget?.name ?? ""}" tidak akan lagi menerima notifikasi transaksi.`}
        confirmLabel="Ya, Hapus"
      />
    </div>
  );
}
