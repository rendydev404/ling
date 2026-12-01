/**
 * Plain class joiner for storefront components in the entry chunk. Unlike `cn` it does NOT pull
 * in tailwind-merge (~9 KB gzip), so only use it where no two classes target the same property.
 */
export { clsx as cx } from "clsx";
