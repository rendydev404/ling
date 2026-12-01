// Shape returned by GET /api/access/:token (port of loadOrderAccess in src/lib/order-access-data.ts).
import type { ProductType } from "@/types/database";

export interface AccessAsset {
  id: string;
  title: string;
  kind: "file" | "external_url" | "license_key";
  licenseKey?: string | null;
}

export interface AccessItem {
  productId: string;
  title: string;
  type: ProductType;
  courseSlug?: string | null;
  assets: AccessAsset[];
  /** Ebooks unlocked by this product, read in the Member Area reader. */
  ebooks: Array<{ id: string; title: string }>;
  deliveryNote?: string | null;
  booking?: { date: string; start: string; end: string; meetingLink: string | null; status: string } | null;
  tickets: Array<{ code: string; status: string }>;
  event?: { date: string | null; location: string | null; meetingUrl: string | null } | null;
  membership?: { status: string; expiresAt: string | null; communityLink: string | null } | null;
  shipping?: { status: string; courier: string | null; tracking: string | null } | null;
}

export interface OrderAccessData {
  orderNumber: string;
  buyerName: string;
  buyerEmail: string;
  paidAt: string | null;
  items: AccessItem[];
}
