"use client";

import * as React from "react";
import Link from "next/link";
import { usePathname } from "next/navigation";
import {
  BookOpen,
  CalendarClock,
  ChevronRight,
  Crown,
  FileDown,
  GraduationCap,
  Grid2x2,
  Home,
  LogOut,
  Receipt,
  ShieldCheck,
  Store,
  UserRound,
  X,
} from "lucide-react";
import { cn } from "@/lib/utils";
import { BrandLogo } from "@/components/ui/brand-logo";

const NAV = [
  { href: "/member", label: "Dashboard", shortLabel: "Beranda", icon: Home, exact: true, tone: "bg-brand-50 text-brand-700" },
  { href: "/member/ebooks", label: "Perpustakaan Ebook", shortLabel: "Ebook", icon: BookOpen, tone: "bg-iris-50 text-iris-700" },
  { href: "/member/kelas", label: "Kelas Saya", shortLabel: "Kelas", icon: GraduationCap, tone: "bg-accent-50 text-accent-700" },
  { href: "/member/pesanan", label: "Riwayat Pesanan", shortLabel: "Pesanan", icon: Receipt, tone: "bg-warm-50 text-warm-700" },
  { href: "/member/jadwal", label: "Jadwal & Tiket", shortLabel: "Jadwal", icon: CalendarClock, tone: "bg-warm-50 text-warm-700" },
  { href: "/member/membership", label: "Membership", shortLabel: "Member", icon: Crown, tone: "bg-iris-50 text-iris-700" },
  { href: "/member/digital", label: "File & Link Digital", shortLabel: "File", icon: FileDown, tone: "bg-brand-50 text-brand-700" },
  { href: "/member/akun", label: "Akun Saya", shortLabel: "Akun", icon: UserRound, tone: "bg-accent-50 text-accent-700" },
];
const PRIMARY = NAV.slice(0, 4);
const SECONDARY = NAV.slice(4);

function isActive(pathname: string, href: string, exact?: boolean) {
  return exact ? pathname === href : pathname === href || pathname.startsWith(`${href}/`);
}

export function MemberShell({
  children,
  brandName,
  memberName,
  memberEmail,
  isAdmin,
}: {
  children: React.ReactNode;
  brandName: string;
  memberName: string;
  memberEmail: string;
  isAdmin: boolean;
}) {
  const pathname = usePathname();
  const [sheetOpen, setSheetOpen] = React.useState(false);
  const active = NAV.find((n) => isActive(pathname, n.href, n.exact)) ?? NAV[0];
  const secondaryActive = SECONDARY.some((n) => isActive(pathname, n.href, n.exact));
  const initials = (memberName || memberEmail).trim().slice(0, 1).toUpperCase();

  React.useEffect(() => {
    if (!sheetOpen) return;
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && setSheetOpen(false);
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [sheetOpen]);

  const signOut = (
    <form action="/api/auth/signout" method="post">
      <button
        type="submit"
        className="flex h-11 w-full items-center justify-center gap-2 rounded-xl border border-danger-200 bg-white px-3.5 text-sm font-semibold text-danger-700 transition-colors hover:bg-danger-50 cursor-pointer"
      >
        <LogOut className="h-4 w-4" />
        Keluar
      </button>
    </form>
  );

  const avatar = (size: string) => (
    <span
      className={cn(
        "flex shrink-0 items-center justify-center rounded-full bg-gradient-to-br from-brand-500 to-brand-700 font-bold text-white",
        size
      )}
    >
      {initials}
    </span>
  );

  return (
    <div className="min-h-screen bg-canvas lg:flex">
      {/* Desktop sidebar */}
      <aside className="hidden lg:sticky lg:top-0 lg:block lg:h-screen lg:w-72 lg:shrink-0">
        <div className="flex h-full flex-col border-r border-line bg-white">
          <div className="flex h-16 items-center px-5">
            <Link href="/member" className="flex min-w-0 items-center gap-2.5">
              <BrandLogo size="sm" />
              <div className="min-w-0">
                <p className="truncate text-sm font-bold text-ink">{brandName}</p>
                <p className="text-[11px] font-medium text-muted">Member Area</p>
              </div>
            </Link>
          </div>

          <div className="mx-4 flex items-center gap-3 rounded-2xl bg-hero-brand p-3.5 text-white shadow-raised">
            {avatar("h-10 w-10 text-sm ring-2 ring-white/30")}
            <div className="min-w-0">
              <p className="truncate text-sm font-bold">{memberName || "Member"}</p>
              <p className="truncate text-[11px] text-white/75">{memberEmail}</p>
            </div>
          </div>

          <nav className="flex-1 space-y-1 overflow-y-auto p-4">
            <p className="px-3 pb-1.5 text-[11px] font-semibold uppercase tracking-wider text-subtle">Menu</p>
            {NAV.map((item) => {
              const on = isActive(pathname, item.href, item.exact);
              const Icon = item.icon;
              return (
                <Link
                  key={item.href}
                  href={item.href}
                  className={cn(
                    "group flex items-center gap-3 rounded-xl px-3 py-2.5 text-sm font-semibold transition-all",
                    on ? "bg-brand-50 text-brand-700" : "text-ink-2 hover:bg-canvas hover:text-ink"
                  )}
                >
                  <span
                    className={cn(
                      "flex h-8 w-8 shrink-0 items-center justify-center rounded-lg transition-colors",
                      on ? "bg-brand-600 text-white shadow-brand" : "bg-canvas text-muted group-hover:text-ink"
                    )}
                  >
                    <Icon className="h-4 w-4" />
                  </span>
                  <span className="truncate">{item.label}</span>
                </Link>
              );
            })}
          </nav>

          <div className="space-y-2 border-t border-line p-4">
            {isAdmin && (
              <Link
                href="/admin"
                className="flex h-11 items-center justify-between rounded-xl bg-ink px-3.5 text-sm font-semibold text-white hover:bg-ink-soft"
              >
                <span className="flex items-center gap-2">
                  <ShieldCheck className="h-4 w-4" /> Buka Admin
                </span>
                <ChevronRight className="h-4 w-4" />
              </Link>
            )}
            <Link
              href="/"
              className="flex h-11 items-center justify-between rounded-xl border border-line px-3.5 text-sm font-semibold text-ink hover:bg-canvas"
            >
              <span className="flex items-center gap-2">
                <Store className="h-4 w-4 text-brand-600" /> Kembali ke Toko
              </span>
              <ChevronRight className="h-4 w-4 text-subtle" />
            </Link>
            {signOut}
          </div>
        </div>
      </aside>

      <div className="flex min-w-0 flex-1 flex-col">
        {/* Mobile app bar */}
        <header className="sticky top-0 z-30 flex h-14 items-center justify-between gap-3 border-b border-line/70 bg-white/85 px-4 backdrop-blur-xl lg:hidden">
          <Link href="/member" className="flex min-w-0 items-center gap-2.5">
            <BrandLogo size="sm" />
            <div className="min-w-0">
              <p className="truncate text-[15px] font-bold leading-tight text-ink">{active.label}</p>
              <p className="truncate text-[11px] font-medium leading-tight text-muted">{brandName}</p>
            </div>
          </Link>
          <Link href="/member/akun" aria-label="Akun saya" className="rounded-full ring-2 ring-brand-100">
            {avatar("h-9 w-9 text-sm")}
          </Link>
        </header>

        <main className="mx-auto w-full max-w-6xl flex-1 px-4 pb-[calc(6rem+env(safe-area-inset-bottom))] pt-4 sm:px-6 sm:pt-6 lg:p-8">
          {children}
        </main>
      </div>

      {/* Mobile "more" bottom sheet */}
      <div
        className={cn("fixed inset-0 z-50 lg:hidden", sheetOpen ? "pointer-events-auto" : "pointer-events-none")}
        aria-hidden={!sheetOpen}
      >
        <div
          className={cn("absolute inset-0 bg-ink/50 backdrop-blur-sm transition-opacity duration-300", sheetOpen ? "opacity-100" : "opacity-0")}
          onClick={() => setSheetOpen(false)}
        />
        <div
          role="dialog"
          aria-label="Menu lainnya"
          className={cn(
            "absolute inset-x-0 bottom-0 rounded-t-[28px] bg-white px-4 pt-2.5 shadow-float transition-transform duration-300 ease-out pb-[calc(1rem+env(safe-area-inset-bottom))]",
            sheetOpen ? "translate-y-0" : "translate-y-full"
          )}
        >
          <div className="mx-auto mb-3 h-1.5 w-10 rounded-full bg-line-strong" />
          <div className="flex items-center justify-between pb-3">
            <div className="flex min-w-0 items-center gap-3">
              {avatar("h-11 w-11 text-base")}
              <div className="min-w-0">
                <p className="truncate text-sm font-bold text-ink">{memberName || "Member"}</p>
                <p className="truncate text-xs text-muted">{memberEmail}</p>
              </div>
            </div>
            <button
              type="button"
              onClick={() => setSheetOpen(false)}
              aria-label="Tutup menu"
              className="flex h-10 w-10 items-center justify-center rounded-full bg-canvas text-ink-2 cursor-pointer"
            >
              <X className="h-5 w-5" />
            </button>
          </div>

          <div className="grid grid-cols-4 gap-2 py-2">
            {[...SECONDARY, { href: "/", label: "Toko", shortLabel: "Toko", icon: Store, tone: "bg-canvas text-ink-2" }].map((item) => {
              const Icon = item.icon;
              const on = isActive(pathname, item.href, "exact" in item ? (item.exact as boolean) : false) && item.href !== "/";
              return (
                <Link
                  key={item.href}
                  href={item.href}
                  onClick={() => setSheetOpen(false)}
                  className="flex flex-col items-center gap-1.5 rounded-2xl py-2 active:bg-canvas"
                >
                  <span
                    className={cn(
                      "flex h-12 w-12 items-center justify-center rounded-2xl",
                      on ? "bg-brand-600 text-white shadow-brand" : item.tone
                    )}
                  >
                    <Icon className="h-[22px] w-[22px]" />
                  </span>
                  <span className={cn("text-[11px] font-semibold", on ? "text-brand-700" : "text-ink-2")}>{item.shortLabel}</span>
                </Link>
              );
            })}
          </div>

          <div className="mt-3 space-y-2">
            {isAdmin && (
              <Link
                href="/admin"
                className="flex h-11 items-center justify-center gap-2 rounded-xl bg-ink text-sm font-semibold text-white"
              >
                <ShieldCheck className="h-4 w-4" /> Buka Admin
              </Link>
            )}
            {signOut}
          </div>
        </div>
      </div>

      {/* Mobile bottom tab bar */}
      <nav
        aria-label="Navigasi member"
        className="fixed inset-x-0 bottom-0 z-40 border-t border-line/70 bg-white/92 px-2 pt-1.5 shadow-nav backdrop-blur-xl pb-[calc(0.4rem+env(safe-area-inset-bottom))] lg:hidden"
      >
        <div className="mx-auto flex max-w-md items-stretch justify-around">
          {PRIMARY.map((item) => {
            const Icon = item.icon;
            const on = !sheetOpen && isActive(pathname, item.href, item.exact);
            return (
              <Link
                key={item.href}
                href={item.href}
                onClick={() => setSheetOpen(false)}
                aria-current={on ? "page" : undefined}
                className="group flex min-w-0 flex-1 flex-col items-center gap-1 py-1.5 transition-transform active:scale-95"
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
                  {item.shortLabel}
                </span>
              </Link>
            );
          })}
          <button
            type="button"
            onClick={() => setSheetOpen((v) => !v)}
            aria-expanded={sheetOpen}
            className="group flex min-w-0 flex-1 flex-col items-center gap-1 py-1.5 transition-transform active:scale-95 cursor-pointer"
          >
            <span
              className={cn(
                "flex h-8 w-14 items-center justify-center rounded-full transition-all duration-300",
                sheetOpen || secondaryActive ? "bg-brand-50 text-brand-700" : "text-muted group-hover:text-ink"
              )}
            >
              <Grid2x2 className="h-[21px] w-[21px]" />
            </span>
            <span
              className={cn(
                "text-[11px] leading-none",
                sheetOpen || secondaryActive ? "font-bold text-brand-700" : "font-medium text-muted"
              )}
            >
              Lainnya
            </span>
          </button>
        </div>
      </nav>
    </div>
  );
}
