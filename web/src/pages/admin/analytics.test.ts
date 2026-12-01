import { describe, expect, it } from "vitest";
import { buildLast7Days } from "./analytics";

describe("buildLast7Days", () => {
  const now = new Date(2026, 11, 1, 12); // 1 Dec 2026, local time

  it("buckets raw paid rows by local day", () => {
    const days = buildLast7Days(
      {
        paidRows: [
          { total_amount: "10000", paid_at: new Date(2026, 11, 1, 9).toISOString(), created_at: "" },
          { total_amount: 5000, paid_at: null, created_at: new Date(2026, 10, 30, 23).toISOString() },
          { total_amount: 7000, paid_at: new Date(2026, 10, 1).toISOString(), created_at: "" },
        ],
      },
      now
    );
    expect(days).toHaveLength(7);
    expect(days[6]).toMatchObject({ key: "2026-12-01", revenue: 10000 });
    expect(days[5]).toMatchObject({ key: "2026-11-30", revenue: 5000 });
    expect(days.reduce((sum, d) => sum + d.revenue, 0)).toBe(15000);
  });

  it("accepts pre-bucketed daily totals", () => {
    const days = buildLast7Days({ daily: [{ date: "2026-11-28", revenue: 42 }] }, now);
    expect(days.find((d) => d.key === "2026-11-28")?.revenue).toBe(42);
  });
});
