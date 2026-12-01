import * as React from "react";
import { Link, useParams } from "react-router";
import {
  ArrowLeft,
  ArrowRight,
  Calendar,
  CheckCircle2,
  Clock,
  FileText,
  Lock,
  MapPin,
  PlayCircle,
  ShieldCheck,
  Users,
  Video,
} from "lucide-react";
import { formatDateTimeID, formatIDR } from "@/lib/utils";
import { getQueryState, useApi } from "@/lib/api";
import type { ProductBundle, StorefrontBundle } from "@/lib/api-types";
import { useDocumentHead } from "@/lib/head";
import { productApiPath } from "@/routes/preload";
import { PRODUCT_TYPE_META, ProductTypeIcon } from "@/components/storefront/product-type-meta";
import { PixelScripts } from "@/components/marketing/pixel-scripts";
import { Badge, Card } from "@/components/ui/controls";
import { CoverImage } from "@/components/ui/cover-image";
import { ProductSkeleton } from "@/components/app/skeletons";
import { NotFoundView, PageError } from "@/components/app/states";

const WEEKDAY_NAMES = ["Min", "Sen", "Sel", "Rab", "Kam", "Jum", "Sab"];

/** Catalog row already in memory (home/catalog visit): render instantly while details load. */
function seedFromStorefront(slug: string): ProductBundle | null {
  const bundle = getQueryState<StorefrontBundle>("/api/storefront").data;
  const product = bundle?.products.find((p) => p.slug === slug);
  if (!bundle || !product) return null;
  return {
    product,
    variants: [],
    courseSections: [],
    availability: [],
    orderBumpProduct: null,
    recentDonations: [],
    settings: bundle.settings,
    isDemoMode: bundle.isDemoMode,
  };
}

export function Component() {
  const { slug = "" } = useParams();
  const { data, error, refetch } = useApi<ProductBundle>(productApiPath(slug), { staleTime: 60_000 });
  const seed = React.useMemo(() => (data ? null : seedFromStorefront(slug)), [data, slug]);
  const bundle = data ?? seed;

  useDocumentHead({
    title: bundle
      ? `${bundle.product.title} — ${bundle.settings.brand_name}`
      : error?.status === 404
      ? "Produk Tidak Ditemukan"
      : undefined,
    description: bundle
      ? bundle.product.short_description || bundle.product.description?.slice(0, 160) || bundle.settings.bio
      : undefined,
    image: bundle?.product.thumbnail_url,
  });

  if (!bundle) {
    if (error?.status === 404) return <NotFoundView title="Produk tidak ditemukan" description="Produk ini tidak ada atau belum dipublikasikan." />;
    if (error) return <PageError error={error} onRetry={refetch} />;
    return <ProductSkeleton />;
  }
  if (!data && error?.status === 404) {
    return <NotFoundView title="Produk tidak ditemukan" description="Produk ini tidak ada atau belum dipublikasikan." />;
  }

  return <ProductDetail bundle={bundle} />;
}

function ProductDetail({ bundle }: { bundle: ProductBundle }) {
  const { product, variants, courseSections, availability, orderBumpProduct, recentDonations, settings } = bundle;
  const meta = PRODUCT_TYPE_META[product.type];
  const discountPct =
    product.compare_at_price && product.compare_at_price > product.price
      ? Math.round(
          ((product.compare_at_price - product.price) / product.compare_at_price) * 100
        )
      : 0;

  return (
    <div className="min-h-screen text-ink">
      <PixelScripts pixels={settings.pixels_config} />

      <header className="sticky top-0 z-20 border-b border-line bg-white">
        <div className="mx-auto flex h-14 max-w-3xl items-center justify-between px-4">
          <Link
            to="/"
            className="inline-flex items-center gap-1.5 rounded-lg border border-line bg-white px-2.5 py-1 text-xs font-semibold text-ink shadow-card hover:bg-brand-50"
          >
            <ArrowLeft className="h-4 w-4" />
            @{settings.handle}
          </Link>
          <Link
            to="/member"
            className="rounded-lg border border-transparent bg-iris-600 px-3 py-1 text-xs font-semibold text-white shadow-card hover:bg-iris-700"
          >
            Member Area
          </Link>
        </div>
      </header>

      <main className="mx-auto max-w-3xl px-4 py-8 pb-24">
        <div className="grid grid-cols-1 gap-6">
          {/* Product Header Card */}
          <Card className="p-6 sm:p-8">
            {product.thumbnail_url && (
              <div className="relative mb-6 aspect-[4/3] max-h-[380px] w-full overflow-hidden rounded-2xl border border-line bg-canvas shadow-raised">
                {/* Space is reserved up front (aspect box) so the cover doesn't push content down. */}
                <CoverImage
                  src={product.thumbnail_url}
                  alt={product.title}
                  priority
                  sizes="(min-width: 768px) 768px, 100vw"
                  minWidth={384}
                  className="absolute inset-0 h-full w-full object-cover"
                />
              </div>
            )}

            <div className="flex flex-wrap items-center gap-2 mb-4">
              <span
                className={`inline-flex items-center gap-1.5 rounded-lg border border-line px-2.5 py-1 text-xs font-semibold uppercase shadow-card ${meta.accentBg} ${meta.accentText}`}
              >
                <ProductTypeIcon type={product.type} className="h-3.5 w-3.5" />
                {meta.label}
              </span>
              {discountPct > 0 && <Badge variant="danger">Hemat {discountPct}%</Badge>}
              {product.affiliate_enabled && (
                <Badge variant="info">
                  Komisi Affiliate {product.affiliate_commission_pct}%
                </Badge>
              )}
            </div>

            <h1 className="text-2xl sm:text-3xl font-semibold tracking-tight text-ink">
              {product.title}
            </h1>

            {product.short_description && (
              <p className="mt-2.5 text-sm sm:text-base font-medium text-ink-2 leading-relaxed">
                {product.short_description}
              </p>
            )}

            {/* Price & Primary Action Bar */}
            <div className="mt-6 flex flex-col sm:flex-row sm:items-center sm:justify-between gap-4 rounded-2xl border border-line bg-brand-50 p-5 shadow-raised">
              <div>
                <p className="text-xs font-semibold uppercase tracking-wider text-ink-2">
                  {product.type === "donation" || product.is_pay_what_you_want
                    ? "Nominal Bebas"
                    : product.type === "membership"
                    ? `Langganan (${product.metadata.billing_cycle ?? "monthly"})`
                    : "Harga"}
                </p>
                <div className="mt-0.5 flex items-baseline gap-2.5">
                  <span className="text-2xl font-semibold text-ink">
                    {product.type === "donation" || product.is_pay_what_you_want
                      ? `Mulai ${formatIDR(product.min_price || product.price)}`
                      : product.price === 0
                      ? "Gratis"
                      : formatIDR(product.price)}
                  </span>
                  {product.compare_at_price && product.compare_at_price > product.price && (
                    <span className="text-sm font-semibold text-muted line-through">
                      {formatIDR(product.compare_at_price)}
                    </span>
                  )}
                </div>
              </div>

              <Link
                to={`/checkout/${product.slug}`}
                className="inline-flex h-12 items-center justify-center gap-2 rounded-xl border border-transparent bg-brand-600 px-6 text-sm font-semibold text-white shadow-raised transition-all hover:bg-brand-700 hover:-translate-y-px hover:shadow-float active:scale-[0.98] active:shadow-none"
              >
                <span>{meta.ctaLabel}</span>
                <ArrowRight className="h-4 w-4" />
              </Link>
            </div>

            {/* Description */}
            {product.description && (
              <div className="mt-6 border-t border-line pt-6">
                <h2 className="text-sm font-semibold uppercase tracking-wider text-ink mb-2.5">
                  Deskripsi Lengkap
                </h2>
                <p className="whitespace-pre-line text-sm font-medium leading-relaxed text-ink-2">
                  {product.description}
                </p>
              </div>
            )}
          </Card>

          {/* 1. Digital Product Delivery Info */}
          {product.type === "digital" && (
            <Card className="p-6">
              <h2 className="text-sm font-semibold uppercase tracking-wider text-ink mb-3">
                Pengiriman Instan
              </h2>
              <div className="flex items-start gap-3 rounded-xl border border-line bg-brand-100 p-4 text-xs font-bold text-ink shadow-card">
                <CheckCircle2 className="h-4 w-4 shrink-0 mt-0.5 text-ink" />
                <p>
                  {product.metadata.delivery_note ||
                    "File digital & tautan akses langsung terbuka di Member Area segera setelah pembayaran Midtrans terkonfirmasi."}
                </p>
              </div>
            </Card>
          )}

          {/* 2. Online Course Curriculum */}
          {product.type === "course" && courseSections.length > 0 && (
            <Card className="p-6">
              <div className="flex items-center justify-between mb-4">
                <h2 className="text-sm font-semibold uppercase tracking-wider text-ink">
                  Kurikulum Kelas
                </h2>
                <Badge variant="info">
                  {courseSections.length} Modul ·{" "}
                  {courseSections.reduce((acc, s) => acc + (s.lessons?.length ?? 0), 0)} Materi
                </Badge>
              </div>
              <div className="space-y-4">
                {courseSections.map((section) => (
                  <div
                    key={section.id}
                    className="rounded-xl border border-line overflow-hidden shadow-card"
                  >
                    <div className="bg-iris-50 px-4 py-3 text-xs font-semibold text-ink border-b border-line">
                      {section.title}
                    </div>
                    <ul className="divide-y-2 divide-line bg-white">
                      {(section.lessons ?? []).map((lesson) => (
                        <li
                          key={lesson.id}
                          className="flex items-center justify-between gap-3 px-4 py-3 text-xs"
                        >
                          <div className="flex items-center gap-2.5 min-w-0">
                            {lesson.content_type === "video" ? (
                              <PlayCircle className="h-4 w-4 shrink-0 text-brand-600" />
                            ) : (
                              <FileText className="h-4 w-4 shrink-0 text-iris-700" />
                            )}
                            <span className="font-bold text-ink break-words">
                              {lesson.title}
                            </span>
                          </div>
                          <div className="flex items-center gap-2 shrink-0">
                            <span className="font-semibold text-muted">
                              {lesson.duration_minutes} mnt
                            </span>
                            {lesson.is_free_preview ? (
                              <Badge variant="success">Preview</Badge>
                            ) : (
                              <Lock className="h-3.5 w-3.5 text-ink" />
                            )}
                          </div>
                        </li>
                      ))}
                    </ul>
                  </div>
                ))}
              </div>
            </Card>
          )}

          {/* 3. 1-on-1 Appointment Details */}
          {product.type === "appointment" && (
            <Card className="p-6">
              <h2 className="text-sm font-semibold uppercase tracking-wider text-ink mb-4">
                Detail Sesi 1-on-1
              </h2>
              <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
                <div className="rounded-xl border border-line bg-brand-50 p-3.5 shadow-card">
                  <div className="flex items-center gap-1.5 text-xs font-semibold text-ink-2">
                    <Clock className="h-3.5 w-3.5" /> Durasi
                  </div>
                  <p className="mt-1 text-sm font-semibold text-ink">
                    {product.metadata.duration_minutes ?? 60} Menit
                  </p>
                </div>
                <div className="rounded-xl border border-line bg-iris-50 p-3.5 shadow-card">
                  <div className="flex items-center gap-1.5 text-xs font-semibold text-ink-2">
                    <Video className="h-3.5 w-3.5" /> Platform
                  </div>
                  <p className="mt-1 text-sm font-semibold text-ink">
                    {product.metadata.meeting_platform || "Google Meet / Zoom"}
                  </p>
                </div>
                <div className="rounded-xl border border-line bg-brand-50 p-3.5 shadow-card">
                  <div className="flex items-center gap-1.5 text-xs font-semibold text-ink-2">
                    <Calendar className="h-3.5 w-3.5" /> Hari Tersedia
                  </div>
                  <p className="mt-1 text-sm font-semibold text-ink">
                    {availability.length > 0
                      ? availability.map((a) => WEEKDAY_NAMES[a.day_of_week]).join(", ")
                      : "Senin - Jumat"}
                  </p>
                </div>
              </div>
            </Card>
          )}

          {/* 4. Event / Webinar Details */}
          {product.type === "event" && (
            <Card className="p-6">
              <h2 className="text-sm font-semibold uppercase tracking-wider text-ink mb-4">
                Informasi Acara
              </h2>
              <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
                <div className="rounded-xl border border-line bg-brand-50 p-3.5 shadow-card">
                  <div className="flex items-center gap-1.5 text-xs font-semibold text-ink-2">
                    <Calendar className="h-3.5 w-3.5" /> Jadwal
                  </div>
                  <p className="mt-1 text-sm font-semibold text-ink">
                    {product.metadata.event_date
                      ? formatDateTimeID(product.metadata.event_date)
                      : "Segera diumumkan"}
                  </p>
                </div>
                <div className="rounded-xl border border-line bg-iris-50 p-3.5 shadow-card">
                  <div className="flex items-center gap-1.5 text-xs font-semibold text-ink-2">
                    <MapPin className="h-3.5 w-3.5" /> Lokasi
                  </div>
                  <p className="mt-1 text-sm font-semibold text-ink">
                    {product.metadata.event_location || "Online Webinar"}
                  </p>
                </div>
                <div className="rounded-xl border border-line bg-brand-50 p-3.5 shadow-card">
                  <div className="flex items-center gap-1.5 text-xs font-semibold text-ink-2">
                    <Users className="h-3.5 w-3.5" /> Sisa Kuota
                  </div>
                  <p className="mt-1 text-sm font-semibold text-ink">
                    {product.stock_quantity !== null ? `${product.stock_quantity} Kursi` : "Terbuka"}
                  </p>
                </div>
              </div>
            </Card>
          )}

          {/* 5. Physical Product Variants */}
          {product.type === "physical" && variants.length > 0 && (
            <Card className="p-6">
              <h2 className="text-sm font-semibold uppercase tracking-wider text-ink mb-3">
                Pilihan Varian
              </h2>
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                {variants.map((v) => (
                  <div
                    key={v.id}
                    className="flex items-center justify-between rounded-xl border border-line bg-canvas p-3.5 shadow-card"
                  >
                    <div>
                      <p className="text-sm font-semibold text-ink">{v.name}</p>
                      <p className="text-xs font-medium text-muted">
                        Stok: {v.stock_quantity} · {v.weight_grams}g
                      </p>
                    </div>
                    <span className="text-sm font-semibold text-brand-700">
                      {formatIDR(v.price_override ?? product.price)}
                    </span>
                  </div>
                ))}
              </div>
            </Card>
          )}

          {/* 6. Membership Benefits */}
          {product.type === "membership" && (product.metadata.benefits?.length ?? 0) > 0 && (
            <Card className="p-6">
              <h2 className="text-sm font-semibold uppercase tracking-wider text-ink mb-3">
                Benefit Eksklusif Member
              </h2>
              <ul className="space-y-2.5">
                {product.metadata.benefits?.map((b, idx) => (
                  <li key={idx} className="flex items-start gap-2.5 text-sm font-medium text-ink">
                    <CheckCircle2 className="h-4 w-4 shrink-0 mt-0.5 text-brand-600" />
                    <span>{b}</span>
                  </li>
                ))}
              </ul>
            </Card>
          )}

          {/* 7. Donation Wall of Supporters */}
          {product.type === "donation" && recentDonations.length > 0 && (
            <Card className="p-6">
              <h2 className="text-sm font-semibold uppercase tracking-wider text-ink mb-4">
                Dukungan Terbaru
              </h2>
              <div className="space-y-3">
                {recentDonations.map((d) => (
                  <div
                    key={d.id}
                    className="rounded-xl border border-line bg-canvas p-3.5 shadow-card"
                  >
                    <div className="flex items-center justify-between">
                      <span className="text-xs font-semibold text-ink">
                        {d.is_anonymous ? "Pendukung Anonim" : d.supporter_name}
                      </span>
                      <span className="rounded-md border border-line bg-brand-100 px-2 py-0.5 text-xs font-semibold text-ink">
                        {formatIDR(d.amount)}
                      </span>
                    </div>
                    {d.message && (
                      <p className="mt-1.5 text-xs font-medium text-ink-2 leading-relaxed">
                        {d.message}
                      </p>
                    )}
                  </div>
                ))}
              </div>
            </Card>
          )}

          {/* Order Bump Preview Teaser */}
          {orderBumpProduct && (
            <Card className="p-5 bg-iris-50">
              <p className="text-xs font-semibold uppercase tracking-wider text-iris-700">
                Penawaran Spesial Tersedia di Checkout
              </p>
              <p className="mt-1 text-sm font-semibold text-ink">
                {product.order_bump_headline || `Tambahkan ${orderBumpProduct.title}`}
              </p>
              <p className="mt-0.5 text-xs font-semibold text-ink-2">
                Harga bundling khusus{" "}
                <span className="font-semibold text-ink">
                  {formatIDR(product.order_bump_price ?? orderBumpProduct.price)}
                </span>{" "}
                (normal {formatIDR(orderBumpProduct.price)}).
              </p>
            </Card>
          )}

          {/* Trust Bar */}
          <div className="flex items-center justify-center gap-2 text-xs font-bold text-ink-2 pt-2">
            <ShieldCheck className="h-4 w-4 text-brand-600" />
            <span>Transaksi aman otomatis via Midtrans (QRIS, Virtual Account, GoPay, OVO, DANA)</span>
          </div>
        </div>
      </main>
    </div>
  );
}
