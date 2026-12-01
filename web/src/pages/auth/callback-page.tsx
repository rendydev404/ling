import * as React from "react";
import { Link, useNavigate } from "react-router";
import { Loader2, ShieldAlert } from "lucide-react";
import { getSupabase } from "@/lib/supabase";
import { safeNext } from "@/lib/nav";
import { useDocumentHead } from "@/lib/head";
import { Card } from "@/components/ui/controls";

/**
 * Supabase auth redirect target (email confirmation, magic link, OAuth). supabase-js finishes the
 * PKCE code exchange itself (`detectSessionInUrl`); we then go to a validated same-origin `next`.
 */
export function Component() {
  useDocumentHead({ title: "Memverifikasi akun…", noindex: true });
  const navigate = useNavigate();
  const [failed, setFailed] = React.useState<string | null>(null);

  React.useEffect(() => {
    let alive = true;
    const params = new URLSearchParams(window.location.search);
    const hash = new URLSearchParams(window.location.hash.replace(/^#/, ""));
    const next = safeNext(params.get("next"), "/member");
    const urlError = params.get("error_description") || hash.get("error_description");

    (async () => {
      if (urlError) {
        setFailed(urlError);
        return;
      }
      const client = await getSupabase();
      if (!client) {
        setFailed("Database belum terhubung.");
        return;
      }
      // getSession() resolves after supabase-js has processed the code / tokens in the URL.
      const { data, error } = await client.auth.getSession();
      if (!alive) return;
      if (error || !data.session) {
        setFailed(error?.message || "Tautan verifikasi tidak valid atau sudah kedaluwarsa.");
        return;
      }
      navigate(next, { replace: true });
    })().catch(() => alive && setFailed("Gagal memverifikasi sesi. Coba masuk kembali."));

    return () => {
      alive = false;
    };
  }, [navigate]);

  return (
    <div className="flex min-h-screen items-center justify-center bg-canvas px-4 py-14">
      <Card className="w-full max-w-md p-6 text-center">
        {failed ? (
          <>
            <div className="mx-auto flex h-14 w-14 items-center justify-center rounded-2xl border border-line bg-danger-100 shadow-card">
              <ShieldAlert className="h-7 w-7 text-ink" />
            </div>
            <h1 className="mt-4 text-lg font-semibold text-ink">Verifikasi gagal</h1>
            <p className="mt-1.5 text-xs font-medium text-muted">{failed}</p>
            <Link
              to="/login"
              className="mt-5 inline-block text-xs font-semibold text-ink underline decoration-2 underline-offset-4"
            >
              Masuk kembali
            </Link>
          </>
        ) : (
          <>
            <Loader2 className="mx-auto h-8 w-8 animate-spin text-brand-600" />
            <h1 className="mt-4 text-lg font-semibold text-ink">Memverifikasi akun…</h1>
            <p className="mt-1.5 text-xs font-medium text-muted">Mohon tunggu sebentar.</p>
          </>
        )}
      </Card>
    </div>
  );
}
