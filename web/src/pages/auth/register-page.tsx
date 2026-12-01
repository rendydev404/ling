import * as React from "react";
import { Link, useNavigate } from "react-router";
import { Lock, Mail, Phone, User } from "lucide-react";
import { getSupabase, isSupabaseConfigured } from "@/lib/supabase";
import { useDocumentHead } from "@/lib/head";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { CustomSelect } from "@/components/ui/custom-select";
import { AuthFrame } from "@/components/ui/auth-frame";
import { useToast } from "@/components/ui/custom-toast";

export function Component() {
  useDocumentHead({ title: "Daftar — Ling", noindex: true });
  const navigate = useNavigate();
  const { toast } = useToast();

  const [fullName, setFullName] = React.useState("");
  const [email, setEmail] = React.useState("");
  const [phone, setPhone] = React.useState("");
  const [password, setPassword] = React.useState("");
  const [role, setRole] = React.useState("buyer");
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
      const supabase = await getSupabase();
      if (!supabase) return;
      const { error } = await supabase.auth.signUp({
        email: email.trim(),
        password,
        options: {
          data: {
            full_name: fullName.trim(),
            phone: phone.trim(),
            role,
          },
        },
      });

      if (error) {
        toast({ type: "error", title: "Pendaftaran gagal", description: error.message });
        return;
      }

      toast({
        type: "success",
        title: "Akun berhasil dibuat",
        description: "Silakan lanjut ke dashboard Anda.",
      });
      navigate(role === "affiliate" ? "/affiliate" : "/member", { replace: true });
    } finally {
      setLoading(false);
    }
  }

  return (
    <AuthFrame
      title="Buat akun baru"
      subtitle="Akses produk yang Anda beli, atau bergabung sebagai Affiliate Partner."
      footer={
        <>
          Sudah punya akun?{" "}
          <Link to="/login" className="font-semibold text-brand-600 hover:text-brand-700">
              Masuk di sini
            </Link>
        </>
      }
    >
          <form onSubmit={handleSubmit} className="space-y-4">
            <Input
              label="Nama Lengkap"
              required
              value={fullName}
              onChange={(e) => setFullName(e.target.value)}
              placeholder="Nama lengkap Anda"
              leftIcon={<User className="h-4 w-4" />}
            />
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
              label="Nomor WhatsApp"
              required
              value={phone}
              onChange={(e) => setPhone(e.target.value)}
              placeholder="081234567890"
              leftIcon={<Phone className="h-4 w-4" />}
            />
            <CustomSelect
              label="Tujuan Akun"
              value={role}
              onChange={setRole}
              options={[
                {
                  value: "buyer",
                  label: "Pembeli / Member",
                  description: "Akses produk digital, kursus online, jadwal, dan membership",
                },
                {
                  value: "affiliate",
                  label: "Affiliate Partner",
                  description: "Promosikan produk dan dapatkan komisi per penjualan",
                },
              ]}
            />
            <Input
              label="Kata Sandi"
              type="password"
              required
              minLength={6}
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              placeholder="Minimal 6 karakter"
              leftIcon={<Lock className="h-4 w-4" />}
            />
            <Button type="submit" className="w-full" size="lg" isLoading={loading}>
              Daftar Akun
            </Button>
          </form>
    </AuthFrame>
  );
}
