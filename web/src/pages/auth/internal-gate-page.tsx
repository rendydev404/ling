import * as React from "react";
import { useNavigate } from "react-router";
import { Lock, Mail, ShieldCheck } from "lucide-react";
import { getSupabase, isSupabaseConfigured } from "@/lib/supabase";
import { useDocumentHead } from "@/lib/head";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Card } from "@/components/ui/controls";
import { BrandLogo } from "@/components/ui/brand-logo";
import { useToast } from "@/components/ui/custom-toast";

const PRIMARY_ADMIN_EMAIL = "rendyakun50@gmail.com";

export function Component() {
  useDocumentHead({ title: "Workspace Gate", noindex: true });
  const navigate = useNavigate();
  const { toast } = useToast();

  const [email, setEmail] = React.useState("");
  const [password, setPassword] = React.useState("");
  const [loading, setLoading] = React.useState(false);

  async function handleAdminSignIn(e: React.FormEvent) {
    e.preventDefault();
    if (!isSupabaseConfigured()) {
      toast({
        type: "error",
        title: "Database belum terhubung",
        description: "Periksa konfigurasi Supabase Anda.",
      });
      return;
    }

    setLoading(true);
    try {
      const supabase = await getSupabase();
      if (!supabase) return;
      const normalizedEmail = email.trim().toLowerCase();

      const { data, error } = await supabase.auth.signInWithPassword({
        email: normalizedEmail,
        password,
      });

      if (error || !data.user) {
        toast({
          type: "error",
          title: "Otentikasi ditolak",
          description: "Kredensial tidak valid.",
        });
        return;
      }

      let isAllowed = normalizedEmail === PRIMARY_ADMIN_EMAIL;
      if (!isAllowed) {
        const { data: profile } = await supabase
          .from("profiles")
          .select("role")
          .eq("id", data.user.id)
          .single();
        isAllowed = profile?.role === "admin";
      }

      if (!isAllowed) {
        await supabase.auth.signOut();
        toast({
          type: "error",
          title: "Akses ditolak",
          description: "Halaman ini khusus pemilik sistem.",
        });
        return;
      }

      toast({ type: "success", title: "Akses Owner dibuka" });
      navigate("/admin", { replace: true });
    } finally {
      setLoading(false);
    }
  }

  return (
    <div className="min-h-screen flex flex-col items-center justify-center px-4 py-10">
      <div className="w-full max-w-md space-y-5">
        <div className="inline-flex items-center gap-2 rounded-xl border border-line bg-iris-50 px-3.5 py-1.5 text-xs font-bold uppercase tracking-wider text-ink shadow-card">
          <ShieldCheck className="h-4 w-4 text-iris-700" />
          Private Owner Gate
        </div>

        <Card className="p-6 sm:p-7">
          <div className="flex items-center gap-3.5 mb-6">
            <BrandLogo size="md" />
            <div>
              <h1 className="text-lg font-bold text-ink">Akses Konsol Pemilik</h1>
              <p className="text-xs font-semibold text-muted">
                Halaman otentikasi internal terproteksi
              </p>
            </div>
          </div>

          <form onSubmit={handleAdminSignIn} className="space-y-4">
            <Input
              label="Email Administrator"
              type="email"
              required
              autoComplete="username"
              value={email}
              onChange={(e) => setEmail(e.target.value)}
              placeholder="admin@domain.com"
              leftIcon={<Mail className="h-4 w-4" />}
            />
            <Input
              label="Kata Sandi"
              type="password"
              required
              autoComplete="current-password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              placeholder="••••••••••••••••"
              leftIcon={<Lock className="h-4 w-4" />}
            />
            <Button type="submit" className="w-full" size="lg" isLoading={loading}>
              Buka Dashboard Admin
            </Button>
          </form>
        </Card>
      </div>
    </div>
  );
}
