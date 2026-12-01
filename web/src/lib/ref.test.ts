import { describe, expect, it } from "vitest";
import { REF_MAX_AGE, buildRefCookie, parseRefParam } from "./ref";

describe("parseRefParam", () => {
  it("uppercases a valid code", () => {
    expect(parseRefParam("?ref=budi_01")).toBe("BUDI_01");
    expect(parseRefParam("utm_source=ig&ref=Abc-123")).toBe("ABC-123");
  });

  it("rejects missing, too short/long or unsafe codes", () => {
    expect(parseRefParam("")).toBeNull();
    expect(parseRefParam("?ref=")).toBeNull();
    expect(parseRefParam("?ref=ab")).toBeNull();
    expect(parseRefParam(`?ref=${"a".repeat(33)}`)).toBeNull();
    expect(parseRefParam("?ref=a%3Bb%3Dc")).toBeNull(); // "a;b=c" (cookie injection)
    expect(parseRefParam("?ref=bad%20code")).toBeNull();
    expect(parseRefParam("?ref=%3Cscript%3E")).toBeNull();
  });

  it("accepts the 3 and 32 character boundaries", () => {
    expect(parseRefParam("?ref=abc")).toBe("ABC");
    expect(parseRefParam(`?ref=${"z".repeat(32)}`)).toBe("Z".repeat(32));
  });
});

describe("buildRefCookie", () => {
  it("matches the old proxy cookie (30 days, Path=/, Lax)", () => {
    expect(REF_MAX_AGE).toBe(2592000);
    expect(buildRefCookie("BUDI")).toBe("ling_ref=BUDI; Max-Age=2592000; Path=/; SameSite=Lax");
  });
});
