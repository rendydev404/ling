"use client";

import * as React from "react";
import Link from "next/link";
import { usePathname } from "next/navigation";
import { ArrowLeft, Home, LayoutGrid, Receipt, Share2, UserRound, Users } from "lucide-react";
import { cn } from "@/lib/utils";
import { BrandLogo } from "@/components/ui/brand-logo";
import { useToast } from "@/components/ui/custom-toast";

type Tab = { href: string; label: string; icon: React.ComponentType<{ className?: string }>; exact?: boolean; prefetch?: boolean };

function isActive(pathname: string, tab: Tab) {
  return tab.exact ? pathname === tab.href : pathname === tab.href || pathname.startsWith(`${tab.href}/`);
}

/**
 * Mobile-first app frame for customer pages: compact top app bar + iOS/Android-style bottom tab bar.
 * On desktop (lg+) the tab bar becomes inline top navigation.
 */
export function StoreAppShell({
  brandName,
  handle,
  affiliateEnabled,
  title,
  backHref,
  children,
  bottomNav = true,
}: {
  brandName: string;
  handle?: string;
  affiliateEnabled?: boolean;
  /** When set, the app bar shows a back button + page title instead of the brand. */
  title?: string;
  backHref?: string;
  children: React.ReactNode;
  bottomNav?: boolean;
}) {
  const pathname = usePathname();
  const { toast } = useToast();

  const tabs: Tab[] = [
    { href: "/", label: "Beranda", icon: Home, exact: true },
    { href: "/products", label: "Katalog", icon: LayoutGrid },
    { href: "/member/pesanan", label: "Pesanan", icon: Receipt, prefetch: false },
    ...(affiliateEnabled ? [{ href: "/affiliate", label: "Affiliate", icon: Users, prefetch: false } as Tab] : []),
    { href: "/member", label: "Akun", icon: UserRound, exact: true, prefetch: false },
  ];

  async function share() {
    const url = window.location.href;
    try {
      if (navigator.share) {
        await navigator.share({ title: brandName, url });
        return;
      }
      await navigator.clipboard.writeText(url);
      toast({ type: "success", title: "Tautan halaman disalin" });
    } catch {
      /* user dismissed the share sheet */
    }
  }

  return (
    <div className="flex min-h-screen flex-col bg-canvas text-ink">
      <header className="sticky top-0 z-30 border-b border-line/70 bg-white/85 backdrop-blur-xl">
        <div className="mx-auto flex h-14 max-w-6xl items-center gap-3 px-4 sm:h-16 sm:px-6">
          {title ? (
            <>
              <Link
                href={backHref || "/"}
                aria-label="Kembali"
                className="-ml-1.5 flex h-10 w-10 shrink-0 items-center justify-center rounded-xl text-ink transition-colors hover:bg-canvas active:scale-95"
              >
                <ArrowLeft className="h-5 w-5" />
              </Link>
              <div className="min-w-0 flex-1">
                <p className="truncate text-[15px] font-bold leading-tight">{title}</p>
                <p className="truncate text-[11px] font-medium text-muted">{brandName}</p>
              </div>
            </>
          ) : (
            <Link href="/" className="flex min-w-0 flex-1 items-center gap-2.5">
              <BrandLogo size="sm" />
              <div className="min-w-0">
                <p className="truncate text-[15px] font-bold leading-tight">{brandName}</p>
                {handle && <p className="truncate text-[11px] font-medium text-muted">@{handle}</p>}
              </div>
            </Link>
          )}

          <nav aria-label="Navigasi utama" className="hidden items-center gap-1 lg:flex">
            {tabs.map((tab) => {
              const on = isActive(pathname, tab);
              const Icon = tab.icon;
              return (
                <Link
                  key={tab.href}
                  href={tab.href}
                  prefetch={tab.prefetch}
                  className={cn(
                    "inline-flex h-10 items-center gap-2 rounded-xl px-3.5 text-sm font-semibold transition-colors",
                    on ? "bg-brand-50 text-brand-700" : "text-ink-2 hover:bg-canvas hover:text-ink"
                  )}
                >
                  <Icon className="h-4 w-4" />
                  {tab.label}
                </Link>
              );
            })}
          </nav>

          <button
            type="button"
            onClick={share}
            aria-label="Bagikan halaman"
            className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl border border-line bg-white text-ink-2 shadow-card transition-all hover:text-brand-700 active:scale-95 cursor-pointer"
          >
            <Share2 className="h-[18px] w-[18px]" />
          </button>
        </div>
      </header>

      <div className={cn("flex-1", bottomNav && "pb-[calc(5.5rem+env(safe-area-inset-bottom))] lg:pb-0")}>{children}</div>

      {bottomNav && (
        <nav
          aria-label="Navigasi bawah"
          className="fixed inset-x-0 bottom-0 z-40 border-t border-line/70 bg-white/92 px-2 pt-1.5 shadow-nav backdrop-blur-xl pb-[calc(0.4rem+env(safe-area-inset-bottom))] lg:hidden"
        >
          <div className="mx-auto flex max-w-md items-stretch justify-around">
            {tabs.map((tab) => {
              const on = isActive(pathname, tab);
              const Icon = tab.icon;
              return (
                <Link
                  key={tab.href}
                  href={tab.href}
                  prefetch={tab.prefetch}
                  aria-current={on ? "page" : undefined}
                  className="group relative flex min-w-0 flex-1 flex-col items-center gap-1 py-1.5 active:scale-95 transition-transform"
                >
                  <span
                    className={cn(
                      "flex h-8 w-14 items-center justify-center rounded-full transition-all duration-300",
                      on ? "bg-brand-50 text-brand-700" : "text-muted group-hover:text-ink"
                    )}
                  >
                    <Icon className={cn("h-[21px] w-[21px] transition-transform duration-300", on && "scale-110")} />
                  </span>
                  <span className={cn("text-[11px] leading-none", on ? "font-bold text-brand-700" : "font-medium text-muted")}>
                    {tab.label}
                  </span>
                </Link>
              );
            })}
          </div>
        </nav>
      )}
    </div>
  );
}
