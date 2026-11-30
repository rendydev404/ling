import * as React from "react";
import {
  BookOpen,
  CalendarClock,
  Crown,
  FileDown,
  HeartHandshake,
  Package,
  Ticket,
} from "lucide-react";
import type { ProductType } from "@/types/database";

export const PRODUCT_TYPE_META: Record<
  ProductType,
  {
    label: string;
    shortLabel: string;
    ctaLabel: string;
    description: string;
    accentBg: string;
    accentText: string;
    icon: React.ComponentType<{ className?: string }>;
  }
> = {
  digital: {
    label: "Produk Digital",
    shortLabel: "Digital",
    ctaLabel: "Beli & Unduh Instan",
    description: "E-book, template, preset, atau file digital dengan pengiriman otomatis.",
    accentBg: "bg-brand-50",
    accentText: "text-brand-700",
    icon: FileDown,
  },
  course: {
    label: "Kelas Online",
    shortLabel: "Course",
    ctaLabel: "Daftar Kelas Sekarang",
    description: "Materi video & artikel terstruktur dengan progress tracker.",
    accentBg: "bg-iris-50",
    accentText: "text-iris-700",
    icon: BookOpen,
  },
  appointment: {
    label: "Konsultasi 1-on-1",
    shortLabel: "Booking",
    ctaLabel: "Pilih Jadwal & Booking",
    description: "Pesan slot waktu privat untuk konsultasi atau coaching.",
    accentBg: "bg-warm-50",
    accentText: "text-warm-700",
    icon: CalendarClock,
  },
  event: {
    label: "Event & Webinar",
    shortLabel: "Event",
    ctaLabel: "Pesan Tiket Sekarang",
    description: "Tiket live webinar atau workshop lengkap dengan E-Ticket otomatis.",
    accentBg: "bg-danger-50",
    accentText: "text-danger-700",
    icon: Ticket,
  },
  physical: {
    label: "Produk Fisik",
    shortLabel: "Fisik",
    ctaLabel: "Pesan Sekarang",
    description: "Merchandise atau buku cetak dikirim langsung ke alamat Anda.",
    accentBg: "bg-accent-50",
    accentText: "text-accent-700",
    icon: Package,
  },
  donation: {
    label: "Donasi & Support",
    shortLabel: "Support",
    ctaLabel: "Kirim Dukungan",
    description: "Dukung karya kreator dengan nominal pilihan Anda.",
    accentBg: "bg-danger-50",
    accentText: "text-danger-700",
    icon: HeartHandshake,
  },
  membership: {
    label: "Membership",
    shortLabel: "Member",
    ctaLabel: "Gabung Membership",
    description: "Akses komunitas privat dan konten eksklusif berkala.",
    accentBg: "bg-iris-50",
    accentText: "text-iris-700",
    icon: Crown,
  },
};

export function ProductTypeIcon({
  type,
  className = "h-4 w-4",
}: {
  type: ProductType;
  className?: string;
}) {
  const Icon = PRODUCT_TYPE_META[type].icon;
  return <Icon className={className} />;
}
