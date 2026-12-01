import * as React from "react";
import { cx } from "@/lib/cx";

const SIZE_CLASSES = {
  xs: "h-7 w-7",
  sm: "h-9 w-9",
  md: "h-11 w-11",
  lg: "h-14 w-14",
  xl: "h-20 w-20 sm:h-24 sm:w-24",
} as const;

/** Flat vector app-icon mark: corporate blue squircle + tag monogram. */
export function BrandLogo({
  size = "sm",
  className,
}: {
  size?: keyof typeof SIZE_CLASSES;
  className?: string;
}) {
  const id = React.useId().replace(/:/g, "");
  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 64 64"
      aria-hidden="true"
      // A className that sets its own height/width replaces the preset size (cx has no tailwind-merge).
      className={cx("shrink-0 select-none", !/(^|\s)h-/.test(className ?? "") && SIZE_CLASSES[size], className)}
    >
      <defs>
        <linearGradient id={`lg-${id}`} x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#3366ff" />
          <stop offset="1" stopColor="#1a41c4" />
        </linearGradient>
      </defs>
      <rect width="64" height="64" rx="18" fill={`url(#lg-${id})`} />
      <circle cx="52" cy="10" r="16" fill="#ffffff" opacity="0.1" />
      <path
        d="M24 15 h14 l8 9 v22 a4 4 0 0 1 -4 4 h-22 a4 4 0 0 1 -4 -4 v-22 z"
        fill="#ffffff"
        transform="rotate(-8 32 32)"
      />
      <g transform="rotate(-8 32 32)">
        <circle cx="31" cy="21" r="2.6" fill="#2152eb" />
        <path d="M24 28 h5 v11 h9 v5 h-14 z" fill="#2152eb" />
        <circle cx="38" cy="30" r="3.2" fill="#14b8a6" />
      </g>
    </svg>
  );
}
