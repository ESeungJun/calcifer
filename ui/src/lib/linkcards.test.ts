import { expect, test } from "vitest";
import { LINK_CARDS, guideOf } from "./linkcards";

test("연결 카드: 열쇠를 넣어야 하는 카드마다 여는 주소와 순서 안내가 있다(이슈 325)", () => {
  const keyed = LINK_CARDS.filter((c) => c.config.includes("<"));
  expect(keyed.map((c) => c.name)).toEqual(["github", "linear"]);
  for (const c of keyed) {
    expect(c.guide, c.name).toBeTruthy();
    expect(c.guide!.url).toMatch(/^https:\/\//);
    expect(c.guide!.steps.length).toBeGreaterThanOrEqual(3);
    expect(!!c.guide!.check).toBe(!!c.guide!.bad);
  }
  // 브라우저 로그인으로 쓰는 연결은 안내가 필요 없다
  expect(guideOf("notion", "https://mcp.notion.com/mcp", "http")).toBeUndefined();
  // 이름만 github 인 다른 서버에는 공식 토큰 안내를 붙이지 않는다(이슈 338)
  expect(guideOf("github", "https://example.com/mcp", "http")).toBeUndefined();
  expect(guideOf("github", "", "http")).toBeUndefined();
  // 프로그램을 실행하는 연결이 실행 파일 이름을 공식 주소처럼 적어도 붙이지 않는다
  expect(guideOf("github", "https://api.githubcopilot.com/mcp", "stdio")).toBeUndefined();
});

test("연결 카드: GitHub 토큰은 머리글로 꼴을 본다(이슈 325)", () => {
  const check = guideOf("github", "https://api.githubcopilot.com/mcp", "http")!.check!;
  expect(check("github_pat_11ABCDEFG0abc_def")).toBe(true);
  expect(check("ghp_abcDEF123")).toBe(true);
  expect(check("Bearer ghp_abcDEF123")).toBe(false);
  expect(check("abc123")).toBe(false);
});
