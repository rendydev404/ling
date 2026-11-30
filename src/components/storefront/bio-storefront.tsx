"use client";

import * as React from "react";
import Link from "next/link";
import {
  ArrowUpRight,
  BadgeCheck,
  ChevronRight,
  ExternalLink,
  Globe,
  Headphones,
  Instagram,
  LayoutGrid,
  Linkedin,
  Link2,
  Mail,
  MessageCircle,
  Play,
  Receipt,
  ShieldCheck,
  Users,
  Youtube,
  Zap,
} from "lucide-react";
import type { BioBlock, Product, SocialLinkItem, StoreSettings } from "@/types/database";
import { cn, formatIDR, getYouTubeEmbedUrl, isAffiliateProgramEnabled } from "@/lib/utils";
import { resolveStoreTheme } from "@/lib/theme-presets";
import { PRODUCT_TYPE_META, ProductTypeIcon } from "./product-type-meta";
import { ProductCatalogShowcase } from "./product-catalog-showcase";
import { StoreAppShell } from "./store-app-shell";
import { BrandLogo } from "@/components/ui/brand-logo";
import { HeroStoreIllustration, VectorBackdrop } from "@/components/ui/illustrations";

function SocialIcon({ platform }: { platform: SocialLinkItem["platform"] }) {
  const cls = "h-[18px] w-[18px]";
  switch (platform) {
    case "instagram":
      return <Instagram className={cls} />;
    case "youtube":
      return <Youtube className={cls} />;
    case "linkedin":
      return <Linkedin className={cls} />;
    case "whatsapp":
      return <MessageCircle className={cls} />;
    case "email":
      return <Mail className={cls} />;
    case "tiktok":
      return <Play className={cls} />;
    default:
      return <Globe className={cls} />;
  }
}

function getRadiusClass(radius: StoreSettings["theme_config"]["buttonRadius"]): string {
  switch (radius) {
    case "none":
      return "rounded-lg";
    case "md":
      return "rounded-xl";
    case "full":
      return "rounded-3xl";
    default:
      return "rounded-2xl";
  }
}

type QuickAction = {
  href: string;
  label: string;
  icon: React.ComponentType<{ className?: string }>;
  tone: string;
  external?: boolean;
  prefetch?: boolean;
};

export function BioStorefront({
  settings,
  blocks,
  products,
}: {
  settings: StoreSettings;
  blocks: BioBlock[];
  products: Product[];
  isDemoMode?: boolean;
  isMidtransActive?: boolean;
}) {
  const [activeTab, setActiveTab] = React.useState<"shop" | "links">(
    blocks.length > 0 && products.length === 0 ? "links" : "shop"
  );

  const theme = resolveStoreTheme(settings.theme_config);
  const radiusClass = getRadiusClass(theme.buttonRadius);
  const affiliateEnabled = isAffiliateProgramEnabled(settings);
  const support = settings.social_links.find((s) => s.platform === "whatsapp" || s.platform === "email");

  const productMap = React.useMemo(() => {
    const map = new Map<string, Product>();
    for (const p of products) map.set(p.id, p);
    return map;
  }, [products]);

  React.useEffect(() => {
    const timer = window.setTimeout(() => {
      fetch("/api/analytics/track", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ event_type: "page_view" }),
        keepalive: true,
      }).catch(() => {});
    }, 1500);
    return () => window.clearTimeout(timer);
  }, []);

  function trackClick(blockId?: string, productId?: string) {
    fetch("/api/analytics/track", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        event_type: "link_click",
        block_id: blockId ?? null,
        product_id: productId ?? null,
      }),
    }).catch(() => {});
  }

  const surface: React.CSSProperties = { backgroundColor: theme.surfaceColor, borderColor: theme.borderColor };

  const quickActions: QuickAction[] = [
    { href: "/products", label: "Katalog", icon: LayoutGrid, tone: "bg-brand-50 text-brand-700" },
    { href: "/member/pesanan", label: "Pesanan", icon: Receipt, tone: "bg-accent-50 text-accent-700", prefetch: false },
    affiliateEnabled
      ? { href: "/affiliate", label: "Affiliate", icon: Users, tone: "bg-iris-50 text-iris-700", prefetch: false }
      : { href: "/member", label: "Member", icon: ShieldCheck, tone: "bg-iris-50 text-iris-700", prefetch: false },
    support
      ? { href: support.url, label: "Bantuan", icon: Headphones, tone: "bg-warm-50 text-warm-700", external: true }
      : { href: "/member/akun", label: "Akun", icon: Headphones, tone: "bg-warm-50 text-warm-700", prefetch: false },
  ];

  return (
    <StoreAppShell brandName={settings.brand_name} handle={settings.handle} affiliateEnabled={affiliateEnabled}>
      <div style={{ backgroundColor: theme.backgroundColor, color: theme.textColor }}>
        <main className="mx-auto w-full max-w-6xl px-4 pb-10 pt-4 sm:px-6 sm:pt-6">
          {/* HERO — brand gradient card with vector illustration */}
          <section className="relative overflow-hidden rounded-[28px] bg-hero-brand text-white shadow-float animate-fade-up">
            <VectorBackdrop className="absolute inset-0 h-full w-full" />
            <div className="relative grid items-center gap-2 p-5 sm:p-8 md:grid-cols-[1.15fr_1fr] md:gap-6 lg:p-10">
              <div className="min-w-0">
                <div className="flex items-center gap-3">
                  {settings.avatar_url ? (
                    // eslint-disable-next-line @next/next/no-img-element
                    <img
                      src={settings.avatar_url}
                      alt={settings.brand_name}
                      fetchPriority="high"
                      decoding="async"
                      className="h-14 w-14 shrink-0 rounded-2xl bg-white object-cover ring-4 ring-white/20 sm:h-16 sm:w-16"
                    />
                  ) : (
                    <span className="rounded-[18px] ring-4 ring-white/20">
                      <BrandLogo size="lg" />
                    </span>
                  )}
                  <div className="min-w-0">
                    <div className="flex items-center gap-1.5">
                      <h1 className="truncate text-xl font-bold tracking-tight sm:text-2xl lg:text-3xl">
                        {settings.brand_name}
                      </h1>
                      {settings.verified_badge && <BadgeCheck className="h-5 w-5 shrink-0 text-accent-400" />}
                    </div>
                    <p className="truncate text-xs font-medium text-white/70 sm:text-sm">@{settings.handle}</p>
                  </div>
                </div>

                {settings.tagline && (
                  <span className="mt-4 inline-flex items-center gap-1.5 rounded-full bg-white/10 px-3 py-1 text-[11px] font-semibold text-white ring-1 ring-white/20 backdrop-blur">
                    <Zap className="h-3.5 w-3.5 text-warm-400" />
                    {settings.tagline}
                  </span>
                )}

                <p className="mt-3 max-w-xl text-sm leading-relaxed text-white/85 sm:text-[15px]">{settings.bio}</p>

                <div className="mt-5 flex flex-wrap items-center gap-2.5">
                  <Link
                    href="/products"
                    className="inline-flex h-11 items-center gap-2 rounded-xl bg-white px-5 text-sm font-bold text-brand-700 shadow-raised transition-transform hover:-translate-y-px active:scale-[0.98]"
                  >
                    Lihat Katalog
                    <ChevronRight className="h-4 w-4" />
                  </Link>
                  {settings.social_links.length > 0 && (
                    <div className="flex items-center gap-1.5">
                      {settings.social_links.slice(0, 4).map((item, idx) => (
                        <a
                          key={`${item.platform}-${idx}`}
                          href={item.url}
                          target="_blank"
                          rel="noopener noreferrer"
                          aria-label={item.label || item.platform}
                          className="flex h-11 w-11 items-center justify-center rounded-xl bg-white/10 text-white ring-1 ring-white/20 transition-colors hover:bg-white/20"
                        >
                          <SocialIcon platform={item.platform} />
                        </a>
                      ))}
                    </div>
                  )}
                </div>
              </div>

              <HeroStoreIllustration
                title="Ilustrasi toko digital"
                className="mx-auto -mb-2 mt-2 w-full max-w-[300px] sm:max-w-[360px] md:mb-0 md:mt-0 md:max-w-[420px]"
              />
            </div>

            {/* stat strip */}
            <div className="relative grid grid-cols-3 divide-x divide-white/15 border-t border-white/15 bg-white/5 text-center">
              {[
                [String(products.length), "Produk aktif"],
                ["24/7", "Akses otomatis"],
                ["100%", "Pembayaran aman"],
              ].map(([value, label]) => (
                <div key={label} className="px-2 py-3">
                  <p className="text-base font-bold sm:text-lg">{value}</p>
                  <p className="text-[10px] font-medium text-white/70 sm:text-xs">{label}</p>
                </div>
              ))}
            </div>
          </section>

          {/* QUICK ACTIONS — super-app style shortcut grid */}
          <section aria-label="Menu cepat" className="stagger mt-4 grid grid-cols-4 gap-2 sm:gap-3">
            {quickActions.map((a) => {
              const Icon = a.icon;
              const inner = (
                <>
                  <span
                    className={cn(
                      "flex h-12 w-12 items-center justify-center rounded-2xl transition-transform group-hover:-translate-y-0.5 group-active:scale-95 sm:h-14 sm:w-14",
                      a.tone
                    )}
                  >
                    <Icon className="h-[22px] w-[22px] sm:h-6 sm:w-6" />
                  </span>
                  <span className="text-[11px] font-semibold text-ink-2 sm:text-xs">{a.label}</span>
                </>
              );
              const cls =
                "group flex flex-col items-center gap-1.5 rounded-2xl border border-line bg-white px-1 py-3 shadow-card transition-shadow hover:shadow-raised";
              return a.external ? (
                <a key={a.label} href={a.href} target="_blank" rel="noopener noreferrer" className={cls}>
                  {inner}
                </a>
              ) : (
                <Link key={a.label} href={a.href} prefetch={a.prefetch} className={cls}>
                  {inner}
                </Link>
              );
            })}
          </section>

          {/* TRUST STRIP */}
          <section className="mt-3 flex items-center gap-3 overflow-x-auto rounded-2xl border border-line bg-white p-3 shadow-card scrollbar-none sm:justify-around">
            {[
              { icon: Zap, label: "Akses instan setelah bayar", tone: "text-brand-600 bg-brand-50" },
              { icon: ShieldCheck, label: "QRIS, VA & E-Wallet", tone: "text-accent-700 bg-accent-50" },
              { icon: BadgeCheck, label: "Toko terverifikasi", tone: "text-iris-700 bg-iris-50" },
            ].map(({ icon: Icon, label, tone }) => (
              <div key={label} className="flex shrink-0 items-center gap-2 pr-2">
                <span className={cn("flex h-8 w-8 items-center justify-center rounded-lg", tone)}>
                  <Icon className="h-4 w-4" />
                </span>
                <span className="whitespace-nowrap text-xs font-semibold text-ink-2">{label}</span>
              </div>
            ))}
          </section>

          {/* SEGMENTED TABS */}
          {blocks.length > 0 && (
            <div className="mt-6 grid grid-cols-2 gap-1 rounded-2xl bg-line/70 p-1 sm:w-96">
              {(
                [
                  { id: "shop", label: `Katalog (${products.length})`, icon: LayoutGrid },
                  { id: "links", label: `Tautan (${blocks.length})`, icon: Link2 },
                ] as const
              ).map((t) => (
                <button
                  key={t.id}
                  type="button"
                  onClick={() => setActiveTab(t.id)}
                  className={cn(
                    "inline-flex h-10 items-center justify-center gap-1.5 rounded-xl text-sm font-semibold transition-all cursor-pointer",
                    activeTab === t.id ? "bg-white text-ink shadow-card" : "text-muted hover:text-ink"
                  )}
                >
                  <t.icon className="h-4 w-4" />
                  {t.label}
                </button>
              ))}
            </div>
          )}

          {(activeTab === "shop" || blocks.length === 0) && (
            <section className="mt-6">
              <div className="mb-3 flex items-end justify-between">
                <div>
                  <h2 className="text-lg font-bold text-ink sm:text-xl">Produk & Layanan</h2>
                  <p className="text-xs text-muted sm:text-sm">Pilih, bayar, dan langsung dapat akses.</p>
                </div>
                {products.length > 0 && (
                  <Link
                    href="/products"
                    className="inline-flex items-center gap-0.5 text-sm font-semibold text-brand-600 hover:text-brand-700"
                  >
                    Semua <ChevronRight className="h-4 w-4" />
                  </Link>
                )}
              </div>
              <ProductCatalogShowcase
                products={products}
                theme={theme}
                onProductClick={(productId) => trackClick(undefined, productId)}
              />
            </section>
          )}

          {activeTab === "links" && blocks.length > 0 && (
            <section className="stagger mx-auto mt-6 max-w-2xl space-y-3">
              {blocks.map((block) => {
                if (block.type === "heading") {
                  return (
                    <h2 key={block.id} className="pt-3 text-xs font-bold uppercase tracking-wider text-muted">
                      {block.title}
                    </h2>
                  );
                }

                if (block.type === "divider") {
                  return <hr key={block.id} className="my-4 border-t" style={{ borderColor: theme.borderColor }} />;
                }

                if (block.type === "text") {
                  return (
                    <div
                      key={block.id}
                      className={cn("border p-4 text-sm leading-relaxed shadow-card", radiusClass)}
                      style={{ ...surface, color: theme.mutedTextColor }}
                    >
                      {block.title && (
                        <p className="mb-1 font-bold" style={{ color: theme.textColor }}>
                          {block.title}
                        </p>
                      )}
                      <p>{block.subtitle}</p>
                    </div>
                  );
                }

                if (block.type === "video" && block.url) {
                  const embedUrl = getYouTubeEmbedUrl(block.url);
                  if (!embedUrl) return null;
                  return (
                    <div key={block.id} className={cn("overflow-hidden border shadow-card", radiusClass)} style={surface}>
                      <div className="aspect-video w-full">
                        <iframe
                          src={embedUrl}
                          title={block.title || "Video"}
                          loading="lazy"
                          className="h-full w-full"
                          allow="accelerometer; autoplay; clipboard-write; encrypted-media; gyroscope; picture-in-picture"
                          allowFullScreen
                        />
                      </div>
                      {block.title && (
                        <div className="border-t px-4 py-3 text-sm font-semibold" style={{ borderColor: theme.borderColor }}>
                          {block.title}
                        </div>
                      )}
                    </div>
                  );
                }

                if (block.type === "image" && block.image_url) {
                  const content = (
                    <div className={cn("overflow-hidden border shadow-card", radiusClass)} style={surface}>
                      {/* eslint-disable-next-line @next/next/no-img-element */}
                      <img src={block.image_url} alt={block.title || "Banner"} loading="lazy" className="h-44 w-full object-cover" />
                      {block.title && (
                        <div className="border-t px-4 py-3 text-sm font-semibold" style={{ borderColor: theme.borderColor }}>
                          {block.title}
                        </div>
                      )}
                    </div>
                  );
                  return block.url ? (
                    <a
                      key={block.id}
                      href={block.url}
                      target="_blank"
                      rel="noopener noreferrer"
                      onClick={() => trackClick(block.id)}
                      className="block"
                    >
                      {content}
                    </a>
                  ) : (
                    <div key={block.id}>{content}</div>
                  );
                }

                if (block.type === "product" && block.product_id) {
                  const product = productMap.get(block.product_id);
                  if (!product) return null;
                  const meta = PRODUCT_TYPE_META[product.type];
                  const isFeatured = block.layout_style === "featured";

                  return (
                    <Link
                      key={block.id}
                      href={`/p/${product.slug}`}
                      onClick={() => trackClick(block.id, product.id)}
                      className={cn(
                        "group flex items-center gap-3.5 border shadow-card transition-all hover:-translate-y-px hover:shadow-raised active:scale-[0.99]",
                        radiusClass,
                        isFeatured ? "p-4" : "p-3.5"
                      )}
                      style={surface}
                    >
                      <div
                        className={cn(
                          "flex shrink-0 items-center justify-center overflow-hidden rounded-xl",
                          isFeatured ? "h-16 w-16" : "h-12 w-12",
                          meta.accentBg,
                          meta.accentText
                        )}
                      >
                        {product.thumbnail_url ? (
                          // eslint-disable-next-line @next/next/no-img-element
                          <img src={product.thumbnail_url} alt={product.title} loading="lazy" className="h-full w-full object-cover" />
                        ) : (
                          <ProductTypeIcon type={product.type} className="h-5 w-5" />
                        )}
                      </div>
                      <div className="min-w-0 flex-1">
                        <span
                          className={cn(
                            "mb-1 inline-flex rounded-md px-2 py-0.5 text-[10px] font-bold uppercase",
                            meta.accentBg,
                            meta.accentText
                          )}
                        >
                          {block.badge_text || meta.shortLabel}
                        </span>
                        <h3 className="truncate text-sm font-bold">{product.title}</h3>
                        <p className="mt-0.5 text-sm font-bold" style={{ color: theme.accentColor }}>
                          {product.type === "donation" || product.is_pay_what_you_want
                            ? `Mulai ${formatIDR(product.min_price || product.price)}`
                            : product.price === 0
                            ? "Gratis"
                            : formatIDR(product.price)}
                        </p>
                      </div>
                      <span
                        className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl"
                        style={{ backgroundColor: theme.accentColor, color: theme.accentTextColor }}
                      >
                        <ArrowUpRight className="h-4 w-4" />
                      </span>
                    </Link>
                  );
                }

                const isExternal = block.url?.startsWith("http");
                const linkClass = cn(
                  "group flex items-center justify-between gap-3 border px-4 py-3.5 shadow-card transition-all hover:-translate-y-px hover:shadow-raised active:scale-[0.99]",
                  radiusClass
                );
                const inner = (
                  <>
                    <div className="min-w-0">
                      <div className="flex items-center gap-2">
                        <span className="truncate text-sm font-bold">{block.title}</span>
                        {block.badge_text && (
                          <span className="rounded-md bg-accent-50 px-1.5 py-0.5 text-[10px] font-bold text-accent-700">
                            {block.badge_text}
                          </span>
                        )}
                      </div>
                      {block.subtitle && (
                        <p className="mt-0.5 truncate text-xs" style={{ color: theme.mutedTextColor }}>
                          {block.subtitle}
                        </p>
                      )}
                    </div>
                    <ExternalLink className="h-4 w-4 shrink-0 text-subtle transition-transform group-hover:translate-x-0.5" />
                  </>
                );

                return isExternal ? (
                  <a
                    key={block.id}
                    href={block.url || "#"}
                    target="_blank"
                    rel="noopener noreferrer"
                    onClick={() => trackClick(block.id)}
                    className={linkClass}
                    style={surface}
                  >
                    {inner}
                  </a>
                ) : (
                  <Link key={block.id} href={block.url || "/"} onClick={() => trackClick(block.id)} className={linkClass} style={surface}>
                    {inner}
                  </Link>
                );
              })}
            </section>
          )}
        </main>

        <footer className="border-t border-line bg-white py-5">
          <div className="mx-auto flex max-w-6xl flex-col items-center justify-between gap-2 px-4 text-xs text-muted sm:flex-row sm:px-6">
            <div className="flex items-center gap-2">
              <BrandLogo size="xs" className="h-6 w-6" />
              <span className="font-bold text-ink">{settings.brand_name}</span>
            </div>
            <p className="text-center sm:text-right">
              Pembayaran aman didukung Midtrans · QRIS, Virtual Account, E-Wallet
            </p>
          </div>
        </footer>
      </div>
    </StoreAppShell>
  );
}
