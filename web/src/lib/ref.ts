/** Affiliate last-click attribution: `?ref=CODE` on any URL → 30-day `ling_ref` cookie (old proxy.ts). */

export const REF_COOKIE = "ling_ref";
export const REF_MAX_AGE = 60 * 60 * 24 * 30;
const REF_RE = /^[a-zA-Z0-9_-]{3,32}$/;

/** Returns the normalised (UPPERCASE) referral code from a query string, or null when absent/invalid. */
export function parseRefParam(search: string): string | null {
  let value: string | null;
  try {
    value = new URLSearchParams(search).get("ref");
  } catch {
    return null;
  }
  if (!value || !REF_RE.test(value)) return null;
  return value.toUpperCase();
}

export function buildRefCookie(code: string): string {
  return `${REF_COOKIE}=${code}; Max-Age=${REF_MAX_AGE}; Path=/; SameSite=Lax`;
}

export function captureRefCookie(search: string = typeof location !== "undefined" ? location.search : ""): string | null {
  const code = parseRefParam(search);
  if (code && typeof document !== "undefined") {
    document.cookie = buildRefCookie(code);
  }
  return code;
}
