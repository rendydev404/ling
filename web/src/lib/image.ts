/**
 * Vercel Image Optimization for product covers stored in Supabase public storage.
 * Allowed widths must match `images.sizes` in vercel.json.
 */
export const IMAGE_WIDTHS = [64, 128, 256, 384, 640, 828, 1080] as const;
const SUPABASE_PUBLIC_RE = /^https:\/\/[a-z0-9-]+\.supabase\.co\/storage\/v1\/object\/public\//i;

export function isOptimizableUrl(url: string | null | undefined): url is string {
  return typeof url === "string" && SUPABASE_PUBLIC_RE.test(url);
}

export function optimizedImageUrl(url: string, width: number, quality = 70): string {
  return `/_vercel/image?url=${encodeURIComponent(url)}&w=${width}&q=${quality}`;
}

/** srcSet over the allowed widths between `min` and `max` (inclusive). */
export function buildSrcSet(url: string, min = 128, max = 1080): string {
  return IMAGE_WIDTHS.filter((w) => w >= min && w <= max)
    .map((w) => `${optimizedImageUrl(url, w)} ${w}w`)
    .join(", ");
}

function isLocalHost(): boolean {
  if (typeof location === "undefined") return false;
  return /^(localhost|127\.|0\.0\.0\.0|\[::1\])/.test(location.hostname);
}

/** Optimisation only runs on Vercel (production build, non-local host). */
export const imageOptimizationEnabled = import.meta.env.PROD && !isLocalHost();
