/** Admin page chunks, shared by the router and the idle preloader. */
export const adminPages = {
  overview: () => import("@/pages/admin/overview"),
  analytics: () => import("@/pages/admin/analytics"),
  affiliates: () => import("@/pages/admin/affiliates"),
  builder: () => import("@/pages/admin/builder"),
  ebooks: () => import("@/pages/admin/ebooks"),
  integrations: () => import("@/pages/admin/integrations"),
  orders: () => import("@/pages/admin/orders"),
  products: () => import("@/pages/admin/products"),
  vouchers: () => import("@/pages/admin/vouchers"),
};

/** Lighter pages first; the two big managers (products, ebooks) last. */
export function preloadAdminPages() {
  const order: Array<keyof typeof adminPages> = ["overview", "orders", "vouchers", "affiliates", "analytics", "integrations", "builder", "products", "ebooks"];
  for (const key of order) void adminPages[key]().catch(() => {});
}
