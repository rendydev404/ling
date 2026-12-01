import * as React from "react";

export const DEFAULT_TITLE = "Ling — Storefront & Creator Monetization";
export const DEFAULT_DESCRIPTION =
  "Platform Link-in-Bio, Produk Digital, Kelas Online, Konsultasi 1-on-1, Event, Membership, dan Affiliate terintegrasi Midtrans.";

function upsertMeta(attr: "name" | "property", key: string, content: string): HTMLMetaElement {
  let el = document.head.querySelector<HTMLMetaElement>(`meta[${attr}="${key}"]`);
  if (!el) {
    el = document.createElement("meta");
    el.setAttribute(attr, key);
    document.head.appendChild(el);
  }
  el.setAttribute("content", content);
  return el;
}

/** Per-page <title>, meta description, robots noindex and referrer policy (replaces Next metadata). */
export function useDocumentHead({
  title,
  description,
  noindex,
  noReferrer,
  image,
}: {
  title?: string | null;
  description?: string | null;
  noindex?: boolean;
  noReferrer?: boolean;
  image?: string | null;
}) {
  React.useEffect(() => {
    document.title = title || DEFAULT_TITLE;
    upsertMeta("name", "description", description || DEFAULT_DESCRIPTION);
    if (title) upsertMeta("property", "og:title", title);
    if (description) upsertMeta("property", "og:description", description);
    if (image) upsertMeta("property", "og:image", image);
  }, [title, description, image]);

  React.useEffect(() => {
    if (!noindex) return;
    const el = upsertMeta("name", "robots", "noindex, nofollow");
    return () => el.remove();
  }, [noindex]);

  React.useEffect(() => {
    if (!noReferrer) return;
    const el = upsertMeta("name", "referrer", "no-referrer");
    return () => el.remove();
  }, [noReferrer]);
}
