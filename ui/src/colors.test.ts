// 강조색(--accent·--accent-soft)은 상태·뜻이 있는 작은 표시에만 쓴다(이슈 431, RULES 20).
// 제목 띠·카드 바탕·안내 상자를 꾸미려고 강조색을 깔면 화면이 억지로 칠해진다(사용자 2026-12-21: "억지로 색상 쓰지마").
// 아래 BASELINE 은 이 시험을 넣을 때 있던 자리다. 새로 강조색 바탕을 쓰려면 무채색으로 되는지 먼저 보고,
// 사용자가 확인하거나 손써야 하는 신호일 때만 이유와 함께 더한다(꼬리표·스위치·고른 칸·링크는 무채색). 지운 자리는 목록에서도 지운다.
import { join } from "node:path";
import { expect, test } from "vitest";
import { rules, short, styleOf, svelteFiles } from "./cssrules";

const BASELINE = new Set([
  // 남은 자리는 모두 '내 확인이 필요해요'·경고다(이슈 431 사용자 결정: 주황은 그 신호에만)
  "lib/AiTurn.svelte:.review .role.has-fix::before", // 검토가 고칠 것을 찾음
  "lib/Chat.svelte:.long.over", // 대화가 넘쳐 요약이 필요함
  "lib/GitHistory.svelte:.handoff", // 이어받을 일이 있음(role=alert)
  "lib/Settings.svelte:.bar i.warn", // 사용 한도가 가까움
  "lib/Sidebar.svelte:.update", // 새 버전 설치를 물음
  "lib/StatusPanel.svelte:.fill.warn", // 맥락이 거의 참
  "lib/UsageBar.svelte:i.warn", // 사용 한도가 가까움
]);

/** 강조색을 바탕으로 까는 규칙의 선택자 */
export function accentFills(css: string): string[] {
  return rules(css)
    .filter(([, body]) => /background(-color)?\s*:\s*var\(--accent(-soft)?\)/.test(body))
    .map(([sel]) => sel);
}

test("검사기가 강조색 바탕을 찾는다", () => {
  expect(accentFills(".head { background: var(--accent-soft); }")).toEqual([".head"]);
  expect(accentFills(".a, .b { background-color: var(--accent); }")).toEqual([".a", ".b"]);
  expect(accentFills(".x { background: var(--surface); color: var(--accent-text); }")).toEqual([]);
});

test("새 자리에 강조색 바탕을 깔지 않는다", () => {
  const files = svelteFiles(join(__dirname));
  expect(files.length).toBeGreaterThan(30);
  const found = files.flatMap((f) => accentFills(styleOf(f)).map((sel) => `${short(f)}:${sel}`));
  expect(found.filter((k) => !BASELINE.has(k)), "무채색(--surface-hover 등)으로 바꾸거나, 상태 표시라면 이유와 함께 BASELINE 에 더하세요").toEqual([]);
  expect([...BASELINE].filter((k) => !found.includes(k)), "지운 자리는 BASELINE 에서도 지우세요").toEqual([]);
});
