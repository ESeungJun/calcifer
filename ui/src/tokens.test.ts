// @vitest-environment node
import { expect, test } from "vitest";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

// 어두운 값은 tokens.css 두 곳(data-theme="dark", 컴퓨터 설정 따라가기)에 적어요. 한쪽만 수정하면 색이 조용히 갈라지니 같은지 본다.
const css = readFileSync(fileURLToPath(new URL("./tokens.css", import.meta.url)), "utf8");

function block(after: string): Record<string, string> {
  const start = css.indexOf("{", css.indexOf(after)) + 1;
  const body = css.slice(start, css.indexOf("}", start));
  return Object.fromEntries(
    [...body.matchAll(/(--[\w-]+)\s*:\s*([^;]+);/g)].map((m) => [m[1], m[2].trim()]),
  );
}

test("어두운 토큰 두 벌이 같다", () => {
  const fixed = block(':root[data-theme="dark"]');
  const system = block(':root:not([data-theme="light"])');
  expect(Object.keys(fixed).length).toBeGreaterThan(20);
  expect(system).toEqual(fixed);
});

// 이번에 추가한 작은 글자 짝(배지·상태 꼬리표, 11px 굵게)은 두 테마 모두 AA(4.5:1)를 넘어야 한다
function lum(hex: string): number {
  const c = hex.replace("#", "").match(/../g)!.map((h) => parseInt(h, 16) / 255);
  const [r, g, b] = c.map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}
function ratio(a: string, b: string): number {
  const [x, y] = [lum(a), lum(b)].sort((m, n) => n - m);
  return (x + 0.05) / (y + 0.05);
}
test("배지·상태 꼬리표 글자 대비가 AA 를 넘는다", () => {
  const pairs: [string, string][] = [
    ["--text-on-badge", "--badge"],
    ["--success-text", "--success-soft"],
    ["--danger-text", "--danger-soft"],
    ["--accent-text", "--accent-soft"],
    ["--text-2", "--danger-soft"], // 줄 단위 비교의 줄 번호. text-3 은 어두운 초록 바탕에서 4.30 이라 못 미친다
    ["--text-2", "--success-soft"],
    // 말풍선 글자(이슈 94): 내 요청·AI 답 모두 본문 글자 AA
    ["--text-1", "--bubble"],
    ["--text-1", "--ai-bubble"],
    // 첨부 읽음 표시(이슈 139): 바탕 없이 화면 바탕 위에 쓴다
    ["--success-text", "--bg"],
    ["--danger-text", "--bg"],
    ["--text-2", "--bg"],
    // 주 행동 단추 글자와 보조 글자(이슈 431): 목록 바탕 위 보조 글자까지 AA
    ["--text-on-action", "--action"],
    ["--text-on-danger", "--danger"],
    ["--text-3", "--bg"],
    ["--text-3", "--sidebar"],
    ["--text-1", "--surface-selected"],
    ["--text-2", "--surface-selected"], // 고른 줄의 시각·모델 글. text-3 은 이 바탕에서 AA 에 못 미친다
    ["--text-3", "--surface-hover"], // 목록 줄 hover 바탕 위 시각·모델 글(이슈 431 코드 리뷰)
  ];
  for (const theme of [block(":root {"), block(':root[data-theme="dark"]')]) {
    for (const [fg, bg] of pairs) {
      expect(ratio(theme[fg], theme[bg]), `${fg} / ${bg}`).toBeGreaterThanOrEqual(4.5);
    }
  }
});
