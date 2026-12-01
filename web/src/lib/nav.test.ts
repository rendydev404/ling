import { describe, expect, it } from "vitest";
import { loginRedirect, safeNext } from "./nav";

const ORIGIN = "https://ling.example";

describe("safeNext", () => {
  it("allows same-origin absolute paths with query and hash", () => {
    expect(safeNext("/member", "/x", ORIGIN)).toBe("/member");
    expect(safeNext("/member/baca/123?p=2#top", "/x", ORIGIN)).toBe("/member/baca/123?p=2#top");
    expect(safeNext("/admin", "/member", ORIGIN)).toBe("/admin");
  });

  it("falls back for empty or missing values", () => {
    expect(safeNext(null, "/member", ORIGIN)).toBe("/member");
    expect(safeNext(undefined, "/member", ORIGIN)).toBe("/member");
    expect(safeNext("", "/member", ORIGIN)).toBe("/member");
  });

  it("blocks open redirects", () => {
    const bad = [
      "//evil.com",
      "//evil.com/member",
      "/\\evil.com",
      "https://evil.com",
      "http://ling.example.evil.com/",
      "javascript:alert(1)",
      "member",
      " //evil.com",
      "/\t/evil.com",
      "/" + String.fromCharCode(10) + "/evil.com",
    ];
    for (const value of bad) {
      expect(safeNext(value, "/member", ORIGIN)).toBe("/member");
    }
  });
});

describe("loginRedirect", () => {
  it("encodes the current location as next", () => {
    expect(loginRedirect("/member/kelas", "?a=1")).toBe("/login?next=%2Fmember%2Fkelas%3Fa%3D1");
  });
});
