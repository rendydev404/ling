"use client";

import * as React from "react";
import Link from "next/link";
import {
  ArrowUpDown,
  ArrowUpRight,
  Check,
  ChevronDown,
  Flame,
  LayoutGrid,
  List,
  ShoppingBag,
  Sparkles,
  Zap,
} from "lucide-react";
import type { Product, ProductType, StoreSettings } from "@/types/database";
import { cn, formatIDR } from "@/lib/utils";
import { PRODUCT_TYPE_META, ProductTypeIcon } from "./product-type-meta";
import { CustomSearchInput } from "@/components/ui/input";
import {
  CalendarIllustration,
  CourseIllustration,
  EmptyBoxIllustration,
  GrowthIllustration,
  LibraryIllustration,
  PaymentIllustration,
} from "@/components/ui/illustrations";

/** Vector art used as product poster when a product has no uploaded cover. */
function TypeArt({ type, className }: { type: ProductType; className?: string }) {
  switch (type) {
    case "course":
    case "membership":
      return <CourseIllustration className={className} />;
    case "appointment":
    case "event":
      return <CalendarIllustration className={className} />;
    case "digital":
      return <LibraryIllustration className={className} />;
    case "donation":
      return <GrowthIllustration className={className} />;
    default:
      return <PaymentIllustration className={className} />;
  }
}

type SortMode = "featured" | "newest" | "price-asc" | "price-desc";
type ViewMode = "grid" | "list";

const FILTER_TYPES: Array<{ value: "all" | ProductType; label: string }> = [
  { value: "all", label: "Semua" },
  { value: "digital", label: "Digital" },
  { value: "course", label: "Kelas" },
  { value: "appointment", label: "1-on-1" },
  { value: "event", label: "Event" },
  { value: "physical", label: "Fisik" },
  { value: "membership", label: "Member" },
  { value: "donation", label: "Support" },
];

const SORT_OPTIONS: Array<{ value: SortMode; label: string }> = [
  { value: "featured", label: "Unggulan" },
  { value: "newest", label: "Terbaru" },
  { value: "price-asc", label: "Termurah" },
  { value: "price-desc", label: "Termahal" },
];

function getTypePerksLabel(product: Product): string {
  switch (product.type) {
    case "digital":
      return "Unduh Instan";
    case "course":
      return "Materi Terstruktur";
    case "appointment":
      return "Pilih Slot Jadwal";
    case "event":
      return "E-Ticket Resmi";
    case "physical":
      return "Dikirim Kurir";
    case "membership":
      return "Akses Komunitas";
    case "donation":
      return "Nominal Sukarela";
  }
}

function getPosterBg(type: ProductType): string {
  switch (type) {
    case "digital":
      return "bg-brand-50";
    case "course":
    case "membership":
      return "bg-iris-50";
    case "appointment":
    case "event":
      return "bg-warm-50";
    case "physical":
    case "donation":
      return "bg-accent-50";
  }
}

function formatProductPrice(product: Product): string {
  if (product.type === "donation" || product.is_pay_what_you_want) {
    return `Mulai ${formatIDR(product.min_price || product.price)}`;
  }
  if (product.price === 0) {
    return "Gratis";
  }
  return formatIDR(product.price);
}

export function ProductCatalogShowcase({
  products,
  theme,
  onProductClick,
}: {
  products: Product[];
  theme: StoreSettings["theme_config"];
  onProductClick?: (productId: string) => void;
}) {
  const [selectedType, setSelectedType] = React.useState<"all" | ProductType>("all");
  const [searchQuery, setSearchQuery] = React.useState("");
  const [sortMode, setSortMode] = React.useState<SortMode>("featured");
  const [sortOpen, setSortOpen] = React.useState(false);
  const [viewMode, setViewMode] = React.useState<ViewMode>("grid");
  const sortRef = React.useRef<HTMLDivElement>(null);

  React.useEffect(() => {
    if (!sortOpen) return;
    function onDocClick(e: MouseEvent) {
      if (sortRef.current && !sortRef.current.contains(e.target as Node)) {
        setSortOpen(false);
      }
    }
    function onKey(e: KeyboardEvent) {
      if (e.key === "Escape") setSortOpen(false);
    }
    document.addEventListener("mousedown", onDocClick);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDocClick);
      document.removeEventListener("keydown", onKey);
    };
  }, [sortOpen]);

  const accent = theme.accentColor || "#2152eb";
  const accentText = theme.accentTextColor || "#ffffff";

  const countsByType = React.useMemo(() => {
    const map: Record<string, number> = { all: products.length };
    for (const p of products) {
      map[p.type] = (map[p.type] ?? 0) + 1;
    }
    return map;
  }, [products]);

  const spotlightProduct = React.useMemo(() => {
    if (selectedType !== "all" || searchQuery.trim()) return null;
    return products.find((p) => p.is_featured) ?? null;
  }, [products, selectedType, searchQuery]);

  const filteredProducts = React.useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    const list = products.filter((p) => {
      const matchType = selectedType === "all" || p.type === selectedType;
      const matchQuery =
        !q ||
        p.title.toLowerCase().includes(q) ||
        (p.short_description ?? "").toLowerCase().includes(q);
      return matchType && matchQuery;
    });

    return [...list].sort((a, b) => {
      if (sortMode === "price-asc") return a.price - b.price;
      if (sortMode === "price-desc") return b.price - a.price;
      if (sortMode === "newest") {
        return new Date(b.created_at).getTime() - new Date(a.created_at).getTime();
      }
      if (a.is_featured !== b.is_featured) return a.is_featured ? -1 : 1;
      return new Date(b.created_at).getTime() - new Date(a.created_at).getTime();
    });
  }, [products, selectedType, searchQuery, sortMode]);

  // Clean Empty Catalog State (no cluttered 0-count filter chips when catalog has no products yet)
  if (products.length === 0) {
    return (
      <div className="rounded-3xl border border-line bg-white px-6 py-10 text-center shadow-card sm:p-14">
        <EmptyBoxIllustration title="Katalog kosong" className="mx-auto mb-4 h-36 w-auto sm:h-44" />
        <h2 className="text-base sm:text-lg font-bold text-ink">
          Katalog Produk Segera Hadir
        </h2>
        <p className="mx-auto mt-1.5 max-w-md text-xs sm:text-sm font-medium text-muted leading-relaxed">
          Belum ada produk atau layanan yang dipublikasikan saat ini. Silakan kunjungi kembali halaman ini untuk melihat rilisan terbaru.
        </p>
      </div>
    );
  }

  return (
    <div className="space-y-5">
      {/* SPOTLIGHT FEATURED BANNER */}
      {spotlightProduct && (
        <div className="overflow-hidden rounded-3xl border border-line bg-white shadow-raised animate-fade-up">
          <div className="grid grid-cols-1 md:grid-cols-12">
            {/* Visual Left Poster */}
            <div
              className={cn(
                "relative flex h-44 md:h-auto md:col-span-5 items-center justify-center border-b md:border-b-0 md:border-r border-line p-6 overflow-hidden",
                getPosterBg(spotlightProduct.type)
              )}
            >
              {spotlightProduct.thumbnail_url ? (
                // eslint-disable-next-line @next/next/no-img-element
                <img
                  src={spotlightProduct.thumbnail_url}
                  alt={spotlightProduct.title}
                  fetchPriority="high"
                  decoding="async"
                  className="absolute inset-0 h-full w-full object-cover"
                />
              ) : (
                <TypeArt type={spotlightProduct.type} className="h-full max-h-40 w-auto" />
              )}
              <span className="absolute top-3 left-3 inline-flex items-center gap-1 rounded-full bg-white/95 px-2.5 py-1 text-[10px] font-bold uppercase tracking-wider text-warm-700 shadow-card">
                <Sparkles className="h-3 w-3" />
                Sorotan Utama
              </span>
            </div>

            {/* Right Info */}
            <div className="md:col-span-7 p-5 sm:p-6 flex flex-col justify-between gap-4 bg-white">
              <div>
                <div className="flex flex-wrap items-center gap-2 mb-2">
                  <span className="rounded-md border border-line bg-brand-50 px-2 py-0.5 text-[10px] font-bold uppercase text-ink">
                    {PRODUCT_TYPE_META[spotlightProduct.type].label}
                  </span>
                  {spotlightProduct.compare_at_price &&
                    spotlightProduct.compare_at_price > spotlightProduct.price && (
                      <span className="rounded-md border border-line bg-danger-100 px-2 py-0.5 text-[10px] font-bold uppercase text-ink">
                        Hemat{" "}
                        {Math.round(
                          ((spotlightProduct.compare_at_price - spotlightProduct.price) /
                            spotlightProduct.compare_at_price) *
                            100
                        )}
                        %
                      </span>
                    )}
                </div>

                <Link
                  href={`/p/${spotlightProduct.slug}`}
                  onClick={() => onProductClick?.(spotlightProduct.id)}
                  className="text-lg sm:text-xl font-bold text-ink hover:underline leading-snug block"
                >
                  {spotlightProduct.title}
                </Link>
                {spotlightProduct.short_description && (
                  <p className="mt-1.5 text-xs sm:text-sm font-medium text-muted line-clamp-2 leading-relaxed">
                    {spotlightProduct.short_description}
                  </p>
                )}
              </div>

              <div className="flex flex-wrap items-center justify-between gap-3 border-t border-line pt-3.5">
                <div>
                  <p className="text-[10px] font-bold uppercase tracking-wider text-muted">
                    Penawaran Spesial
                  </p>
                  <div className="flex items-baseline gap-2">
                    <span className="text-lg sm:text-xl font-bold text-ink">
                      {formatProductPrice(spotlightProduct)}
                    </span>
                    {spotlightProduct.compare_at_price &&
                      spotlightProduct.compare_at_price > spotlightProduct.price && (
                        <span className="text-xs font-bold text-subtle line-through">
                          {formatIDR(spotlightProduct.compare_at_price)}
                        </span>
                      )}
                  </div>
                </div>

                <div className="flex items-center gap-2">
                  <Link
                    href={`/p/${spotlightProduct.slug}`}
                    onClick={() => onProductClick?.(spotlightProduct.id)}
                    className="inline-flex h-10 items-center rounded-xl border border-line bg-white px-3.5 text-xs font-bold text-ink shadow-card transition-all hover:bg-canvas"
                  >
                    Detail
                  </Link>
                  <Link
                    href={`/checkout/${spotlightProduct.slug}`}
                    onClick={() => onProductClick?.(spotlightProduct.id)}
                    className="inline-flex h-10 items-center gap-1.5 rounded-xl px-4 text-xs font-bold shadow-brand transition-all hover:-translate-y-px active:scale-[0.98]"
                    style={{ backgroundColor: accent, color: accentText }}
                  >
                    <ShoppingBag className="h-3.5 w-3.5" />
                    Ambil Sekarang
                  </Link>
                </div>
              </div>
            </div>
          </div>
        </div>
      )}

      {/* DISCOVERY & FILTER CONTROL PANEL */}
      <div className="space-y-3">
        <div className="flex flex-col sm:flex-row gap-2.5">
          <div className="flex-1">
            <CustomSearchInput
              value={searchQuery}
              onChange={setSearchQuery}
              placeholder="Cari produk digital, kelas, sesi 1-on-1, tiket event..."
            />
          </div>

          <div className="flex items-center justify-between sm:justify-end gap-2">
            {/* Custom Accessible Sort Popover */}
            <div ref={sortRef} className="relative">
              <button
                type="button"
                aria-haspopup="listbox"
                aria-expanded={sortOpen}
                onClick={() => setSortOpen((v) => !v)}
                className="inline-flex h-11 items-center gap-1.5 rounded-xl border border-line bg-white px-3 text-xs font-semibold text-ink shadow-card transition-colors hover:border-line-strong cursor-pointer"
              >
                <ArrowUpDown className="h-3.5 w-3.5 text-ink shrink-0" />
                <span>{SORT_OPTIONS.find((o) => o.value === sortMode)?.label ?? "Unggulan"}</span>
                <ChevronDown
                  className={cn(
                    "h-3.5 w-3.5 text-ink transition-transform",
                    sortOpen && "rotate-180"
                  )}
                />
              </button>

              {sortOpen && (
                <div
                  role="listbox"
                  aria-label="Urutkan produk"
                  className="absolute right-0 z-30 mt-1.5 w-44 overflow-hidden rounded-xl border border-line bg-white p-1 shadow-raised"
                >
                  {SORT_OPTIONS.map((opt) => {
                    const active = opt.value === sortMode;
                    return (
                      <button
                        key={opt.value}
                        type="button"
                        role="option"
                        aria-selected={active}
                        onClick={() => {
                          setSortMode(opt.value);
                          setSortOpen(false);
                        }}
                        className={cn(
                          "flex w-full items-center justify-between rounded-lg px-2.5 py-2 text-left text-xs font-bold transition-colors cursor-pointer",
                          active
                            ? "bg-brand-600 text-white"
                            : "text-ink-2 hover:bg-iris-50 hover:text-ink"
                        )}
                      >
                        <span>{opt.label}</span>
                        {active && <Check className="h-3.5 w-3.5 stroke-[3]" />}
                      </button>
                    );
                  })}
                </div>
              )}
            </div>

            {/* Grid vs List Toggle */}
            <div className="inline-flex h-11 items-center gap-0.5 rounded-xl border border-line bg-white p-1 shadow-card">
              <button
                type="button"
                onClick={() => setViewMode("grid")}
                aria-label="Tampilan Grid"
                className={cn(
                  "flex h-9 w-9 items-center justify-center rounded-lg transition-all cursor-pointer",
                  viewMode === "grid"
                    ? "bg-brand-50 text-brand-700"
                    : "text-muted hover:text-ink"
                )}
              >
                <LayoutGrid className="h-3.5 w-3.5" />
              </button>
              <button
                type="button"
                onClick={() => setViewMode("list")}
                aria-label="Tampilan List"
                className={cn(
                  "flex h-9 w-9 items-center justify-center rounded-lg transition-all cursor-pointer",
                  viewMode === "list"
                    ? "bg-brand-50 text-brand-700"
                    : "text-muted hover:text-ink"
                )}
              >
                <List className="h-3.5 w-3.5" />
              </button>
            </div>
          </div>
        </div>

        {/* Horizontal Category Chips (only non-empty categories + Semua) */}
        <div className="-mx-4 flex items-center gap-2 overflow-x-auto px-4 pb-1 scrollbar-none sm:mx-0 sm:px-0">
          {FILTER_TYPES.map((f) => {
            const count = countsByType[f.value] ?? 0;
            if (f.value !== "all" && count === 0) return null;
            const active = selectedType === f.value;
            return (
              <button
                key={f.value}
                type="button"
                onClick={() => setSelectedType(f.value)}
                className={cn(
                  "inline-flex h-9 shrink-0 items-center gap-1.5 rounded-full border px-3.5 text-xs font-semibold transition-all cursor-pointer active:scale-95",
                  active
                    ? "border-transparent bg-ink text-white shadow-card"
                    : "border-line bg-white text-ink-2 hover:border-line-strong hover:text-ink"
                )}
              >
                {f.value !== "all" && (
                  <ProductTypeIcon type={f.value} className="h-3.5 w-3.5 shrink-0" />
                )}
                <span>{f.label}</span>
                <span
                  className={cn(
                    "rounded-full px-1.5 py-0.5 text-[10px] font-bold leading-none",
                    active ? "bg-white/20 text-white" : "bg-canvas text-muted"
                  )}
                >
                  {count}
                </span>
              </button>
            );
          })}
        </div>
      </div>

      {/* FILTERED RESULTS */}
      {filteredProducts.length === 0 ? (
        <div className="rounded-3xl border border-dashed border-line-strong bg-white px-6 py-10 text-center">
          <EmptyBoxIllustration className="mx-auto mb-3 h-28 w-auto" />
          <p className="text-sm font-bold text-ink">Tidak ada produk yang cocok</p>
          <p className="mt-1 text-xs font-medium text-muted">
            Coba ubah kata kunci pencarian atau pilih kategori lainnya.
          </p>
          <button
            type="button"
            onClick={() => {
              setSelectedType("all");
              setSearchQuery("");
            }}
            className="mt-4 inline-flex h-11 items-center rounded-xl bg-brand-600 px-5 text-sm font-semibold text-white shadow-brand cursor-pointer active:scale-[0.98]"
          >
            Reset Filter
          </button>
        </div>
      ) : viewMode === "grid" ? (
        <div className="stagger grid grid-cols-2 gap-3 sm:gap-4 lg:grid-cols-3 xl:grid-cols-4">
          {filteredProducts.map((product) => {
            const meta = PRODUCT_TYPE_META[product.type];
            const discountPct =
              product.compare_at_price && product.compare_at_price > product.price
                ? Math.round(
                    ((product.compare_at_price - product.price) / product.compare_at_price) *
                      100
                  )
                : 0;

            return (
              <article
                key={product.id}
                className="group relative flex flex-col overflow-hidden rounded-2xl border border-line bg-white shadow-card transition-all duration-200 hover:-translate-y-1 hover:shadow-float"
              >
                {/* Visual Poster Cover */}
                <Link
                  href={`/p/${product.slug}`}
                  onClick={() => onProductClick?.(product.id)}
                  className={cn(
                    "relative flex aspect-[4/3] w-full items-center justify-center overflow-hidden",
                    getPosterBg(product.type)
                  )}
                >
                  {product.thumbnail_url ? (
                    // eslint-disable-next-line @next/next/no-img-element
                    <img
                      src={product.thumbnail_url}
                      alt={product.title}
                      loading="lazy"
                      decoding="async"
                      className="h-full w-full object-cover transition-transform duration-300 group-hover:scale-105"
                    />
                  ) : (
                    <TypeArt type={product.type} className="h-[82%] w-auto transition-transform duration-300 group-hover:scale-105" />
                  )}

                  <span
                    className={cn(
                      "absolute top-2 left-2 inline-flex items-center gap-1 rounded-full bg-white/95 px-2 py-0.5 text-[10px] font-bold uppercase shadow-card backdrop-blur",
                      meta.accentText
                    )}
                  >
                    <ProductTypeIcon type={product.type} className="h-3 w-3" />
                    {meta.shortLabel}
                  </span>

                  {discountPct > 0 ? (
                    <span className="absolute top-2 right-2 rounded-full bg-danger-600 px-2 py-0.5 text-[10px] font-bold text-white shadow-card">
                      -{discountPct}%
                    </span>
                  ) : product.is_featured ? (
                    <span className="absolute top-2 right-2 inline-flex items-center gap-0.5 rounded-full bg-warm-400 px-2 py-0.5 text-[10px] font-bold uppercase text-ink shadow-card">
                      <Sparkles className="h-2.5 w-2.5" />
                      Top
                    </span>
                  ) : null}
                </Link>

                {/* Card Body */}
                <div className="flex flex-1 flex-col justify-between gap-2.5 p-3 sm:p-4">
                  <div>
                    <div className="mb-1.5 hidden flex-wrap items-center gap-1.5 sm:flex">
                      <span className="inline-flex items-center gap-1 rounded-md bg-canvas px-2 py-0.5 text-[10px] font-semibold text-ink-2">
                        <Zap className="h-2.5 w-2.5 text-brand-600" />
                        {getTypePerksLabel(product)}
                      </span>
                      {product.stock_quantity !== null && product.stock_quantity <= 25 && (
                        <span className="inline-flex items-center gap-1 rounded-md bg-warm-50 px-2 py-0.5 text-[10px] font-semibold text-warm-700">
                          <Flame className="h-2.5 w-2.5 text-danger-700" />
                          Sisa {product.stock_quantity}
                        </span>
                      )}
                    </div>

                    <Link
                      href={`/p/${product.slug}`}
                      onClick={() => onProductClick?.(product.id)}
                      className="line-clamp-2 text-[13px] font-bold leading-snug text-ink after:absolute after:inset-0 sm:text-[15px]"
                    >
                      {product.title}
                    </Link>

                    {product.short_description && (
                      <p className="mt-1 hidden text-xs leading-relaxed text-muted line-clamp-2 sm:block">
                        {product.short_description}
                      </p>
                    )}
                  </div>

                  {/* Price & Dual Action Footer */}
                  <div className="flex items-end justify-between gap-2">
                    <div className="min-w-0">
                      {product.compare_at_price && product.compare_at_price > product.price && (
                        <p className="text-[11px] font-bold text-subtle line-through leading-none mb-0.5">
                          {formatIDR(product.compare_at_price)}
                        </p>
                      )}
                      <p className="truncate text-sm font-bold text-brand-700 sm:text-base">
                        {formatProductPrice(product)}
                      </p>
                    </div>

                    <Link
                      href={`/checkout/${product.slug}`}
                      onClick={() => onProductClick?.(product.id)}
                      aria-label={`${product.type === "donation" ? "Dukung" : "Beli"} ${product.title}`}
                      className="relative z-10 inline-flex h-9 w-9 shrink-0 items-center justify-center gap-1 rounded-xl bg-brand-600 text-xs font-semibold text-white shadow-brand transition-all hover:bg-brand-700 active:scale-95 sm:w-auto sm:px-3"
                    >
                      <span className="hidden sm:inline">{product.type === "donation" ? "Dukung" : "Beli"}</span>
                      <ArrowUpRight className="h-4 w-4" />
                    </Link>
                  </div>
                </div>
              </article>
            );
          })}
        </div>
      ) : (
        <div className="space-y-3">
          {filteredProducts.map((product) => {
            const meta = PRODUCT_TYPE_META[product.type];
            return (
              <div
                key={product.id}
                className="group flex flex-col justify-between gap-3.5 rounded-2xl border border-line bg-white p-3.5 shadow-card transition-all hover:-translate-y-px hover:shadow-raised sm:flex-row sm:items-center"
              >
                <div className="flex items-start gap-3.5 min-w-0 flex-1">
                  <Link
                    href={`/p/${product.slug}`}
                    onClick={() => onProductClick?.(product.id)}
                    className={cn(
                      "flex h-16 w-16 shrink-0 items-center justify-center overflow-hidden rounded-xl",
                      getPosterBg(product.type)
                    )}
                  >
                    {product.thumbnail_url ? (
                      // eslint-disable-next-line @next/next/no-img-element
                      <img
                        src={product.thumbnail_url}
                        alt={product.title}
                        loading="lazy"
                        decoding="async"
                        className="h-full w-full object-cover"
                      />
                    ) : (
                      <TypeArt type={product.type} className="h-14 w-auto" />
                    )}
                  </Link>

                  <div className="min-w-0 flex-1">
                    <div className="flex flex-wrap items-center gap-1.5 mb-1">
                      <span
                        className={cn(
                          "rounded-md px-2 py-0.5 text-[10px] font-bold uppercase",
                          meta.accentBg,
                          meta.accentText
                        )}
                      >
                        {meta.label}
                      </span>
                      <span className="text-[11px] font-bold text-muted">
                        · {getTypePerksLabel(product)}
                      </span>
                    </div>
                    <Link
                      href={`/p/${product.slug}`}
                      onClick={() => onProductClick?.(product.id)}
                      className="text-sm sm:text-base font-bold text-ink group-hover:underline block truncate"
                    >
                      {product.title}
                    </Link>
                    {product.short_description && (
                      <p className="mt-0.5 text-xs font-medium text-muted line-clamp-1">
                        {product.short_description}
                      </p>
                    )}
                  </div>
                </div>

                <div className="flex items-center justify-between sm:justify-end gap-3 border-t sm:border-t-0 border-line pt-2.5 sm:pt-0 shrink-0">
                  <div className="sm:text-right">
                    {product.compare_at_price && product.compare_at_price > product.price && (
                      <p className="text-[11px] font-bold text-subtle line-through leading-none">
                        {formatIDR(product.compare_at_price)}
                      </p>
                    )}
                    <p className="text-sm sm:text-base font-bold text-ink">
                      {formatProductPrice(product)}
                    </p>
                  </div>

                  <div className="flex items-center gap-1.5">
                    <Link
                      href={`/p/${product.slug}`}
                      onClick={() => onProductClick?.(product.id)}
                      className="inline-flex h-10 items-center rounded-xl border border-line bg-white px-3.5 text-xs font-semibold text-ink shadow-card hover:border-line-strong"
                    >
                      Detail
                    </Link>
                    <Link
                      href={`/checkout/${product.slug}`}
                      onClick={() => onProductClick?.(product.id)}
                      className="inline-flex h-10 items-center gap-1 rounded-xl bg-brand-600 px-4 text-xs font-semibold text-white shadow-brand hover:bg-brand-700 active:scale-[0.98]"
                    >
                      <span>{product.type === "donation" ? "Dukung" : "Beli"}</span>
                      <ArrowUpRight className="h-3.5 w-3.5" />
                    </Link>
                  </div>
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
