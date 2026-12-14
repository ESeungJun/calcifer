import { describe, expect, it } from "vitest";
import { ago, isoSec } from "./time";

describe("ago", () => {
  const now = Date.UTC(2026, 11, 14, 12) / 1000;
  it("짧은 시간", () => {
    expect(ago(now - 10, now)).toBe("방금");
    expect(ago(now - 125, now)).toBe("2분 전");
    expect(ago(now - 3 * 3600, now)).toBe("3시간 전");
    expect(ago(now - 2 * 86400, now)).toBe("2일 전");
  });
  it("오래된 날짜와 해", () => {
    expect(ago(Date.UTC(2026, 10, 1, 12) / 1000, now)).toBe("11월 1일");
    expect(ago(Date.UTC(2025, 0, 5, 12) / 1000, now)).toBe("2025년 1월 5일");
  });
  it("ISO 읽기", () => {
    expect(isoSec("2026-12-14T12:00:00Z")).toBe(now);
    expect(isoSec("없음")).toBe(0);
  });
});
