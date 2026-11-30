"use client";

import * as React from "react";
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { Lock, Mail } from "lucide-react";
import { createClient, isSupabaseConfigured } from "@/lib/supabase/client";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { AuthFrame } from "@/components/ui/auth-frame";
import { useToast } from "@/components/ui/custom-toast";

function LoginForm() {
  const router = useRouter();
  const searchParams = useSearchParams();
  const explicitNext = searchParams.get("next");
  const { toast } = useToast();

  const [email, setEmail] = React.useState("");
  const [password, setPassword] = React.useState("");
  const [loading, setLoading] = React.useState(false);

  async function handleSubmit(e: React.FormEvent) {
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
      const supabase = createClient();
      const normalized = email.trim().toLowerCase();
      const { error } = await supabase.auth.signInWithPassword({
        email: normalized,
        password,
      });

      if (error) {
        toast({ type: "error", title: "Login gagal", description: error.message });
        return;
      }

      toast({ type: "success", title: "Berhasil masuk" });
      const target =
        explicitNext || (normalized === "rendyakun50@gmail.com" ? "/admin" : "/member");
      router.push(target);
      router.refresh();
    } finally {
      setLoading(false);
    }
  }

  return (
    <AuthFrame
      title="Selamat datang kembali"
      subtitle="Masuk untuk membuka ebook, kelas, tiket, dan komisi affiliate Anda."
      footer={
        <>
          Belum punya akun?{" "}
          <Link href="/register" className="font-semibold text-brand-600 hover:text-brand-700">
              Daftar gratis
            </Link>
        </>
      }
    >
          <form onSubmit={handleSubmit} className="space-y-4">
            <Input
              label="Email"
              type="email"
              required
              value={email}
              onChange={(e) => setEmail(e.target.value)}
              placeholder="nama@email.com"
              leftIcon={<Mail className="h-4 w-4" />}
            />
            <Input
              label="Kata Sandi"
              type="password"
              required
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              placeholder="Masukkan kata sandi"
              leftIcon={<Lock className="h-4 w-4" />}
            />
            <Button type="submit" className="w-full" size="lg" isLoading={loading}>
              Masuk Sekarang
            </Button>
          </form>
    </AuthFrame>
  );
}

export default function LoginPage() {
  return (
    <React.Suspense fallback={<div className="min-h-screen bg-canvas" />}>
      <LoginForm />
    </React.Suspense>
  );
}
