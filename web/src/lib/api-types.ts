/**
 * Response shapes the SPA expects from the Rust API (see docs/rust-migration/api-contract.md).
 * Rows are the Supabase/PostgREST rows from `@/types/database`, passed through unchanged.
 */
import type {
  Affiliate,
  AppointmentAvailability,
  BioBlock,
  CourseSection,
  Order,
  OutboundWebhook,
  Product,
  ProductVariant,
  Profile,
  StoreSettings,
  Voucher,
} from "@/types/database";
import type { PaymentInstructions, PaymentMethodCode } from "@/lib/payment-methods";
import type { AdminEbook, EbookGrant, MemberEbook } from "@/lib/ebooks";
import type { MemberBooking, MemberCourse, MemberMembership, MemberOrder, MemberTicket } from "@/lib/member-types";

export interface StorefrontBundle {
  settings: StoreSettings;
  blocks: BioBlock[];
  products: Product[];
  isDemoMode: boolean;
  /** Optional; the old home page passed `isMidtransConfigured()` (unused by the UI). */
  isMidtransActive?: boolean;
}

export interface RecentDonation {
  id: string;
  supporter_name: string;
  is_anonymous: boolean;
  message: string | null;
  amount: number;
  created_at: string;
}

export interface ProductBundle {
  product: Product;
  variants: ProductVariant[];
  courseSections: CourseSection[];
  availability: AppointmentAvailability[];
  orderBumpProduct: Product | null;
  recentDonations: RecentDonation[];
  settings: StoreSettings;
  isDemoMode: boolean;
}

export interface CheckoutConfig extends ProductBundle {
  enabledPaymentMethods: PaymentMethodCode[];
}

export interface OrderPageData {
  order: {
    order_number: string;
    payment_status: string;
    payment_method: string | null;
    total_amount: number;
    subtotal_amount?: number | null;
    discount_amount?: number | null;
    shipping_amount?: number | null;
    buyer_name: string | null;
    buyer_email: string | null;
    created_at: string | null;
    paid_at: string | null;
    payment_instructions: PaymentInstructions | null;
    payment_expires_at?: string | null;
  } | null;
  item: {
    product_title: string;
    product_type?: string | null;
    quantity?: number | null;
    /** Optional: product slug for the "buy again" link (old page joined products.slug). */
    slug?: string | null;
    /** Name used by the Rust API for the same value. */
    product_slug?: string | null;
  } | null;
  accessUrl: string | null;
  snapRedirectUrl: string | null;
  source: "db" | "midtrans";
}

export interface MeResponse {
  user: { id: string; email: string };
  profile: Profile | null;
  isAdmin: boolean;
}

export interface MemberDashboardData {
  library: MemberEbook[];
  orders: MemberOrder[];
  courses: MemberCourse[];
  memberships: MemberMembership[];
  schedule: { bookings: MemberBooking[]; tickets: MemberTicket[] };
}

export interface MemberDigitalAsset {
  id: string;
  title: string;
  asset_type: "file" | "external_url" | "license_key" | string;
  external_url: string | null;
  license_key_value: string | null;
  product_title?: string | null;
  /** Raw PostgREST embed, used when `product_title` is not flattened server-side. */
  products?: { title?: string } | Array<{ title?: string }> | null;
}

export interface ReaderData {
  ebook: { id: string; title: string; author: string | null; page_count: number | null };
  progress: { page?: number | null; last_page?: number | null; bookmarks?: number[] | null } | null;
  watermark: string;
}

export interface CoursePortalData {
  product: Product;
  sections: CourseSection[];
  completedLessonIds: string[];
  isDemoMode?: boolean;
}

export interface AffiliateMeData {
  affiliate: Affiliate | null;
  products: Product[];
  programEnabled: boolean;
  settings?: StoreSettings;
}

export interface AdminShellData {
  settings: StoreSettings;
  isMidtransActive: boolean;
  isDemoMode?: boolean;
}

export interface AdminRecentOrder {
  id: string;
  order_number: string;
  buyer_name: string;
  buyer_email: string;
  total_amount: number;
  payment_status: string;
  created_at: string;
}

export interface AdminOverviewData {
  revenue: number;
  paidOrders: number;
  productCount: number;
  pageViews: number;
  recentOrders: AdminRecentOrder[];
}

export interface AdminAnalyticsData {
  pageViews: number;
  linkClicks: number;
  paidOrders: number;
  grossRevenue: number;
  /**
   * Either pre-bucketed days (`[{ date: "YYYY-MM-DD", revenue }]`, last 7 days) or the raw paid
   * rows (`[{ total_amount, paid_at, created_at }]`) which the client buckets in local time.
   */
  daily?: Array<{ date: string; revenue: number }>;
  paidRows?: Array<{ total_amount: number | string; paid_at: string | null; created_at: string }>;
  /** Server-bucketed last 7 WIB days (what the Rust API returns); preferred when present. */
  last7Days?: Array<{ key: string; label: string; revenue: number }>;
  conversionRate?: string;
}

export interface AdminAffiliateRow {
  id: string;
  referral_code: string;
  status: string;
  total_clicks: number;
  total_conversions: number;
  total_earned: number | string;
  total_paid_out: number | string;
  created_at: string;
}

export interface AdminAffiliatesData {
  affiliates: AdminAffiliateRow[];
  settings: StoreSettings;
}

export interface AdminEbooksData {
  ebooks: AdminEbook[];
  products: Array<{ id: string; title: string; type: "digital" | "membership"; status: string }>;
  grants: EbookGrant[];
}

export interface ChannelState {
  active: boolean;
  checked_at: string;
  reason?: string;
}

export interface MidtransConfigSummary {
  isConfigured: boolean;
  isProduction: boolean;
  merchantId: string | null;
  clientKeyMasked: string | null;
  serverKeyMasked: string | null;
  signatureKeyMasked: string | null;
  webhookUrl: string;
}

export interface AdminIntegrationsData {
  settings: StoreSettings;
  webhooks: OutboundWebhook[];
  midtransConfig: MidtransConfigSummary;
  configuredMethods: PaymentMethodCode[];
  channels: Partial<Record<PaymentMethodCode, ChannelState>>;
  detectedAt: string | null;
  isDemoMode?: boolean;
}

export interface AdminOrdersData {
  orders: Order[];
  isDemoMode?: boolean;
}
export interface AdminProductsData {
  products: Product[];
  isDemoMode?: boolean;
}
export interface AdminVouchersData {
  vouchers: Voucher[];
  isDemoMode?: boolean;
}
