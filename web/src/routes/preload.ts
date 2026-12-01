import { prefetchQuery } from "@/lib/api";

/** Route chunk loaders, shared by the router (`lazy`) and hover prefetching so the module is fetched once. */
export const loadProductPage = () => import("@/pages/storefront/product-page");
export const loadCheckoutPage = () => import("@/pages/checkout/checkout-page");

export function productApiPath(slug: string) {
  return `/api/products/${encodeURIComponent(slug)}`;
}

/** Desktop hover / keyboard focus on a product card: warm its data + page chunk. */
export function warmProduct(slug: string) {
  prefetchQuery(productApiPath(slug), 60_000);
  void loadProductPage().catch(() => {});
}
