/**
 * Validates a post-login `next` target: only same-origin, path-absolute URLs are allowed
 * (blocks `//evil.com`, `/\evil.com`, `https://evil.com`, `javascript:` …).
 */
export function safeNext(raw: string | null | undefined, fallback = "/member", origin?: string): string {
  if (!raw || typeof raw !== "string") return fallback;
  const value = raw.trim();
  if (!value.startsWith("/") || value.startsWith("//") || value.startsWith("/\\")) return fallback;
  if (/[\u0000-\u001f\u007f]/.test(value)) return fallback;
  const base = origin ?? (typeof location !== "undefined" ? location.origin : "http://localhost");
  try {
    const url = new URL(value, base);
    if (url.origin !== new URL(base).origin) return fallback;
    return `${url.pathname}${url.search}${url.hash}`;
  } catch {
    return fallback;
  }
}

/** `/login?next=<current path>` for auth guards. */
export function loginRedirect(pathname: string, search = ""): string {
  return `/login?next=${encodeURIComponent(`${pathname}${search}`)}`;
}
