import * as React from "react";
import Link from "next/link";
import { ArrowLeft, ShieldCheck, Zap, BadgeCheck } from "lucide-react";
import { SecureAccessIllustration, VectorBackdrop } from "./illustrations";
import { BrandLogo } from "./brand-logo";

/**
 * App-style auth screen. Mobile: brand header with vector art + bottom sheet form.
 * Desktop: split panel (illustration left, form right).
 */
export function AuthFrame({
  title,
  subtitle,
  children,
  footer,
}: {
  title: string;
  subtitle: string;
  children: React.ReactNode;
  footer?: React.ReactNode;
}) {
  return (
    <div className="flex min-h-screen flex-col bg-white lg:grid lg:grid-cols-2 lg:bg-canvas">
      {/* Brand / illustration panel */}
      <div className="relative overflow-hidden bg-hero-brand px-5 pb-16 pt-4 text-white lg:flex lg:flex-col lg:justify-between lg:p-12">
        <VectorBackdrop className="absolute inset-0 h-full w-full" />
        <div className="relative flex items-center justify-between">
          <Link
            href="/"
            aria-label="Kembali ke toko"
            className="flex h-10 w-10 items-center justify-center rounded-xl bg-white/10 ring-1 ring-white/20 transition-colors hover:bg-white/20 lg:w-auto lg:gap-2 lg:px-3.5 lg:text-sm lg:font-semibold"
          >
            <ArrowLeft className="h-5 w-5 lg:h-4 lg:w-4" />
            <span className="hidden lg:inline">Kembali ke toko</span>
          </Link>
          <BrandLogo size="sm" className="ring-2 ring-white/20 rounded-[10px]" />
        </div>

        <SecureAccessIllustration
          title="Akses akun aman"
          className="relative mx-auto mt-2 h-44 w-auto animate-fade-up sm:h-52 lg:mt-0 lg:h-80"
        />

        <div className="relative hidden lg:block">
          <h2 className="text-3xl font-bold tracking-tight">Semua produk Anda, satu aplikasi.</h2>
          <p className="mt-2 max-w-md text-white/80">
            Ebook, kelas online, tiket, dan komisi affiliate tersimpan rapi dan bisa diakses kapan saja.
          </p>
          <div className="mt-6 flex flex-wrap gap-2">
            {[
              [ShieldCheck, "Login aman"],
              [Zap, "Akses instan"],
              [BadgeCheck, "Toko terverifikasi"],
            ].map(([Icon, label]) => {
              const I = Icon as React.ComponentType<{ className?: string }>;
              return (
                <span key={label as string} className="inline-flex items-center gap-1.5 rounded-full bg-white/10 px-3 py-1.5 text-xs font-semibold ring-1 ring-white/20">
                  <I className="h-3.5 w-3.5" /> {label as string}
                </span>
              );
            })}
          </div>
        </div>
      </div>

      {/* Form sheet */}
      <div className="relative -mt-8 flex-1 rounded-t-[28px] bg-white px-5 pb-10 pt-7 shadow-float animate-fade-up sm:px-8 lg:mt-0 lg:flex lg:items-center lg:justify-center lg:rounded-none lg:bg-canvas lg:shadow-none">
        <div className="mx-auto w-full max-w-md lg:rounded-3xl lg:border lg:border-line lg:bg-white lg:p-8 lg:shadow-raised">
          <h1 className="text-2xl font-bold tracking-tight text-ink">{title}</h1>
          <p className="mt-1 text-sm text-muted">{subtitle}</p>
          <div className="mt-6">{children}</div>
          {footer && <div className="mt-6 text-center text-sm text-muted">{footer}</div>}
        </div>
      </div>
    </div>
  );
}
