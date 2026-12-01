import * as React from "react";
import { buildSrcSet, imageOptimizationEnabled, isOptimizableUrl, optimizedImageUrl } from "@/lib/image";

/**
 * Product cover <img>. Supabase public-storage URLs are served through Vercel image optimisation
 * (AVIF/WebP, resized via srcSet/sizes) in production; anything else falls back to the raw URL.
 * `priority` = eager + fetchPriority high (LCP images), otherwise lazy.
 */
export const CoverImage = React.memo(function CoverImage({
  src,
  alt,
  sizes = "(min-width: 1024px) 25vw, 50vw",
  minWidth = 128,
  maxWidth = 1080,
  priority = false,
  className,
}: {
  src: string;
  alt: string;
  sizes?: string;
  minWidth?: number;
  maxWidth?: number;
  priority?: boolean;
  className?: string;
}) {
  const optimize = imageOptimizationEnabled && isOptimizableUrl(src);
  return (
    <img
      src={optimize ? optimizedImageUrl(src, Math.min(640, maxWidth)) : src}
      srcSet={optimize ? buildSrcSet(src, minWidth, maxWidth) : undefined}
      sizes={optimize ? sizes : undefined}
      alt={alt}
      loading={priority ? "eager" : "lazy"}
      fetchPriority={priority ? "high" : undefined}
      decoding="async"
      className={className}
    />
  );
});
