import { describe, expect, it } from "vitest";
import { IMAGE_WIDTHS, buildSrcSet, isOptimizableUrl, optimizedImageUrl } from "./image";

const URL_OK = "https://abcd.supabase.co/storage/v1/object/public/product-covers/a b.webp";

describe("image optimisation helpers", () => {
  it("only optimises Supabase public storage URLs", () => {
    expect(isOptimizableUrl(URL_OK)).toBe(true);
    expect(isOptimizableUrl("https://abcd.supabase.co/storage/v1/object/sign/x.png")).toBe(false);
    expect(isOptimizableUrl("https://evil.com/storage/v1/object/public/x.png")).toBe(false);
    expect(isOptimizableUrl(null)).toBe(false);
  });

  it("builds /_vercel/image URLs with an encoded url, width and q=70", () => {
    expect(optimizedImageUrl(URL_OK, 640)).toBe(`/_vercel/image?url=${encodeURIComponent(URL_OK)}&w=640&q=70`);
  });

  it("uses only the widths allowed in vercel.json", () => {
    expect([...IMAGE_WIDTHS]).toEqual([64, 128, 256, 384, 640, 828, 1080]);
    const set = buildSrcSet(URL_OK, 256, 828);
    expect(set.split(", ").map((p) => p.split(" ")[1])).toEqual(["256w", "384w", "640w", "828w"]);
  });
});
