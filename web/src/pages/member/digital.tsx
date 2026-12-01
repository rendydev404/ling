import * as React from "react";
import { Download, ExternalLink, FileDown, KeyRound } from "lucide-react";
import { Card, EmptyState } from "@/components/ui/controls";
import { useApi, withAccessToken } from "@/lib/api";
import type { MemberDigitalAsset } from "@/lib/api-types";
import { useDocumentHead } from "@/lib/head";
import { MemberSkeleton } from "@/components/app/skeletons";
import { ErrorState } from "@/components/app/states";

/** Download is a browser navigation (no headers): the API accepts `?access_token=` for this GET. */
function DownloadLink({ assetId, className, children }: { assetId: string; className: string; children: React.ReactNode }) {
  const href = `/api/portal/download/${assetId}`;
  return (
    <a
      href={href}
      className={className}
      onClick={async (e) => {
        e.preventDefault();
        window.location.assign(await withAccessToken(href));
      }}
    >
      {children}
    </a>
  );
}

const btn =
  "inline-flex h-9 items-center gap-1.5 rounded-lg border border-transparent bg-brand-600 px-3.5 text-xs font-semibold text-white shadow-card hover:bg-brand-700";

export function Component() {
  useDocumentHead({ title: "File & Link Digital · Member Area", noindex: true });
  const { data, error, refetch } = useApi<{ assets: MemberDigitalAsset[] }>("/api/member/digital");
  if (!data) return error ? <ErrorState error={error} onRetry={refetch} /> : <MemberSkeleton />;

  const assets = (data.assets ?? []).map((a) => {
    const prod = Array.isArray(a.products) ? a.products[0] : a.products;
    return { ...a, product_title: a.product_title ?? prod?.title ?? "Produk Digital" };
  });

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-semibold text-ink">File & Link Digital</h1>
        <p className="mt-1 text-sm font-medium text-muted">
          Unduhan, tautan akses, dan kode lisensi dari produk digital Anda. Ebook dibaca di menu Perpustakaan Ebook.
        </p>
      </div>
      {assets.length === 0 ? (
        <EmptyState
          icon={<FileDown className="h-5 w-5" />}
          title="Belum ada file digital"
          description="File, link, dan lisensi dari produk digital yang Anda beli akan muncul di sini."
        />
      ) : (
        <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
          {assets.map((a) => (
            <Card key={a.id} className="flex flex-col justify-between gap-4 p-5">
              <div>
                <p className="text-[11px] font-bold uppercase tracking-wide text-iris-700">{a.product_title}</p>
                <h3 className="mt-1 text-sm font-semibold text-ink">{a.title}</h3>
                {a.license_key_value && (
                  <div className="mt-3 flex items-center gap-2 rounded-lg border border-line bg-canvas px-3 py-2 font-mono text-xs font-semibold text-ink">
                    <KeyRound className="h-3.5 w-3.5 shrink-0" />
                    <span className="break-all select-all">{a.license_key_value}</span>
                  </div>
                )}
              </div>
              {a.asset_type === "external_url" && a.external_url ? (
                <a href={a.external_url} target="_blank" rel="noopener noreferrer" className={btn}>
                  Buka Akses <ExternalLink className="h-3.5 w-3.5" />
                </a>
              ) : a.asset_type === "file" ? (
                <DownloadLink assetId={a.id} className={btn}>
                  <Download className="h-3.5 w-3.5" /> Unduh File
                </DownloadLink>
              ) : null}
            </Card>
          ))}
        </div>
      )}
    </div>
  );
}
