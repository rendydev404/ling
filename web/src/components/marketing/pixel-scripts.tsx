import * as React from "react";
import type { PixelsConfig } from "@/types/database";

function idle(cb: () => void) {
  const w = window as Window & { requestIdleCallback?: (cb: () => void, opts?: { timeout: number }) => number };
  if (w.requestIdleCallback) w.requestIdleCallback(cb, { timeout: 3000 });
  else window.setTimeout(cb, 1500);
}

/**
 * Marketing pixels (port of next/script strategy="afterInteractive"): the snippets live in a
 * separate chunk that is fetched only when a pixel is configured, after the browser is idle.
 */
export function PixelScripts({ pixels }: { pixels: PixelsConfig | null | undefined }) {
  const metaPixelId = pixels?.metaPixelId ?? "";
  const tiktokPixelId = pixels?.tiktokPixelId ?? "";
  const ga4MeasurementId = pixels?.ga4MeasurementId ?? "";

  React.useEffect(() => {
    if (!metaPixelId && !tiktokPixelId && !ga4MeasurementId) return;
    idle(() => {
      void import("./pixel-inject")
        .then((m) => m.injectPixels({ metaPixelId, tiktokPixelId, ga4MeasurementId }))
        .catch(() => {});
    });
  }, [metaPixelId, tiktokPixelId, ga4MeasurementId]);

  return null;
}
