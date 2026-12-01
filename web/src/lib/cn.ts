import { clsx, type ClassValue } from "clsx";
import { twMerge } from "tailwind-merge";

/** clsx + tailwind-merge (resolves conflicting utilities). Used by forms/admin/member UI (lazy chunks). */
export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs));
}
