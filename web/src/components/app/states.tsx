import * as React from "react";
import { Link, useLocation } from "react-router";
import { RefreshCw, SearchX, WifiOff } from "lucide-react";
import type { ApiError } from "@/lib/api";
import { useDocumentHead } from "@/lib/head";

/** Friendly inline error card with a retry button (API down, network lost, 5xx). */
export function ErrorState({
  error,
  onRetry,
  title = "Gagal memuat data",
  className = "",
}: {
  error?: ApiError | Error | null;
  onRetry?: () => void;
  title?: string;
  className?: string;
}) {
  return (
    <div
      role="alert"
      className={`flex flex-col items-center justify-center rounded-3xl border border-dashed border-line-strong bg-white px-6 py-10 text-center ${className}`}
    >
      <span className="flex h-12 w-12 items-center justify-center rounded-2xl bg-danger-50 text-danger-600">
        <WifiOff className="h-6 w-6" />
      </span>
      <h2 className="mt-3 text-base font-bold text-ink">{title}</h2>
      <p className="mt-1 max-w-sm text-sm leading-relaxed text-muted">
        {error?.message || "Terjadi kesalahan. Silakan coba lagi."}
      </p>
      {onRetry && (
        <button
          type="button"
          onClick={onRetry}
          className="mt-4 inline-flex h-11 items-center gap-2 rounded-xl bg-brand-600 px-5 text-sm font-semibold text-white shadow-brand transition-all hover:bg-brand-700 active:scale-[0.98] cursor-pointer"
        >
          <RefreshCw className="h-4 w-4" />
          Coba lagi
        </button>
      )}
    </div>
  );
}

/** Full-page error used when a whole page's data failed to load. */
export function PageError({ error, onRetry }: { error?: ApiError | Error | null; onRetry?: () => void }) {
  return (
    <div className="flex min-h-screen items-center justify-center bg-canvas px-4 py-10">
      <div className="w-full max-w-md space-y-4">
        <ErrorState error={error} onRetry={onRetry} />
        <div className="text-center">
          <Link to="/" className="text-xs font-semibold text-ink underline decoration-2 underline-offset-4 hover:text-iris-700">
            Kembali ke Storefront
          </Link>
        </div>
      </div>
    </div>
  );
}

export function NotFoundView({
  title = "Halaman tidak ditemukan",
  description = "Tautan yang Anda buka mungkin salah, sudah dihapus, atau belum dipublikasikan.",
}: {
  title?: string;
  description?: string;
}) {
  useDocumentHead({ title: `${title} — Ling`, noindex: true });
  return (
    <div className="flex min-h-screen items-center justify-center bg-canvas px-4 py-14">
      <div className="w-full max-w-md rounded-2xl border border-line bg-white p-6 text-center shadow-card">
        <div className="mx-auto flex h-14 w-14 items-center justify-center rounded-2xl border border-line bg-brand-50 shadow-card">
          <SearchX className="h-7 w-7 text-brand-700" />
        </div>
        <h1 className="mt-4 text-lg font-semibold text-ink">{title}</h1>
        <p className="mt-1.5 text-xs font-medium text-muted">{description}</p>
        <Link
          to="/"
          className="mt-5 inline-flex h-11 items-center justify-center rounded-xl bg-brand-600 px-5 text-sm font-semibold text-white shadow-brand hover:bg-brand-700"
        >
          Kembali ke Beranda
        </Link>
      </div>
    </div>
  );
}

function isChunkLoadError(err: unknown): boolean {
  const msg = err instanceof Error ? err.message : String(err ?? "");
  return /Failed to fetch dynamically imported module|Importing a module script failed|error loading dynamically imported module|Unable to preload CSS/i.test(
    msg
  );
}

class ErrorBoundaryInner extends React.Component<
  { resetKey: string; children: React.ReactNode },
  { error: unknown; resetKey: string }
> {
  state = { error: null as unknown, resetKey: this.props.resetKey };

  static getDerivedStateFromError(error: unknown) {
    return { error };
  }

  static getDerivedStateFromProps(
    props: { resetKey: string },
    state: { error: unknown; resetKey: string }
  ) {
    // Navigating away clears the error.
    return props.resetKey !== state.resetKey ? { error: null, resetKey: props.resetKey } : null;
  }

  componentDidCatch(error: unknown) {
    // A new deploy replaced the hashed chunks: reload once to pick up the fresh index.html.
    try {
      if (isChunkLoadError(error) && !sessionStorage.getItem("ling_chunk_reload")) {
        sessionStorage.setItem("ling_chunk_reload", "1");
        window.location.reload();
      }
    } catch {
      /* storage blocked */
    }
  }

  render() {
    if (!this.state.error) return this.props.children;
    const chunk = isChunkLoadError(this.state.error);
    return (
      <PageError
        error={new Error(chunk ? "Versi aplikasi baru tersedia. Muat ulang halaman." : "Terjadi kesalahan saat menampilkan halaman.")}
        onRetry={() => window.location.reload()}
      />
    );
  }
}

/** App-wide error boundary: render crashes and stale lazy chunks after a new deploy. */
export function AppErrorBoundary({ children }: { children: React.ReactNode }) {
  const { pathname } = useLocation();
  return <ErrorBoundaryInner resetKey={pathname}>{children}</ErrorBoundaryInner>;
}
