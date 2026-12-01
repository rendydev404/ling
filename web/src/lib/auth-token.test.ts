import { describe, expect, it } from "vitest";
import { isSessionFresh, parseStoredSession, supabaseStorageKey } from "./auth-token";

describe("supabaseStorageKey", () => {
  it("derives the supabase-js v2 storage key from the project URL", () => {
    expect(supabaseStorageKey("https://abcd1234.supabase.co")).toBe("sb-abcd1234-auth-token");
    expect(supabaseStorageKey(undefined)).toBeNull();
    expect(supabaseStorageKey("not a url")).toBeNull();
  });
});

describe("parseStoredSession", () => {
  it("reads a stored session", () => {
    const s = parseStoredSession(JSON.stringify({ access_token: "t", refresh_token: "r", expires_at: 10 }));
    expect(s?.access_token).toBe("t");
  });

  it("tolerates garbage", () => {
    expect(parseStoredSession(null)).toBeNull();
    expect(parseStoredSession("{")).toBeNull();
    expect(parseStoredSession(JSON.stringify({ foo: 1 }))).toBeNull();
  });
});

describe("isSessionFresh", () => {
  it("requires more than the skew before expiry", () => {
    expect(isSessionFresh({ expires_at: 1000 }, 900)).toBe(true);
    expect(isSessionFresh({ expires_at: 1000 }, 980)).toBe(false);
    expect(isSessionFresh({}, 980)).toBe(true);
  });
});
