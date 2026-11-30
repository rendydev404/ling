import type { Metadata } from "next";
import Link from "next/link";
import { ShieldAlert } from "lucide-react";
import { loadOrderAccess } from "@/lib/order-access-data";
import { AccessView } from "@/components/checkout/access-view";
import { Card } from "@/components/ui/controls";

export const dynamic = "force-dynamic";

// The token in the URL is a credential: keep it out of search engines and Referer headers
export const metadata: Metadata = {
  title: "Akses Produk",
  robots: { index: false, follow: false },
  referrer: "no-referrer",
};

export default async function AccessPage({ params }: { params: Promise<{ token: string }> }) {
  const { token } = await params;
  const data = await loadOrderAccess(token);

  if (!data) {
    return (
      <div className="min-h-screen px-4 py-14 flex justify-center">
        <Card className="w-full max-w-md p-6 text-center">
          <div className="mx-auto flex h-14 w-14 items-center justify-center rounded-2xl border border-line bg-danger-100 shadow-card">
            <ShieldAlert className="h-7 w-7 text-ink" />
          </div>
          <h1 className="mt-4 text-lg font-semibold text-ink">Link akses tidak valid</h1>
          <p className="mt-1.5 text-xs font-medium text-muted">
            Pastikan kamu membuka link lengkap dari email pembelian, atau pembayaran pesanan ini belum
            selesai.
          </p>
          <Link
            href="/member"
            className="mt-5 inline-block text-xs font-semibold text-ink underline decoration-2 underline-offset-4"
          >
            Buka Member Area
          </Link>
        </Card>
      </div>
    );
  }

  return <AccessView data={data} token={token} />;
}
