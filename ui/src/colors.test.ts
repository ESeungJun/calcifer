// 강조색(--accent·--accent-soft)은 상태·뜻이 있는 작은 표시에만 쓴다(이슈 431, RULES 20).
// 제목 띠·카드 바탕·안내 상자를 꾸미려고 강조색을 깔면 화면이 억지로 칠해진다(사용자 2026-12-21: "억지로 색상 쓰지마").
// 아래 BASELINE 은 이 시험을 넣을 때 있던 자리다. 새로 강조색 바탕을 쓰려면 무채색으로 되는지 먼저 보고,
// 정말 상태 표시(꼬리표·점·스위치·진행 막대·고른 칸)일 때만 이유와 함께 더한다. 지운 자리는 목록에서도 지운다.
import { join } from "node:path";
import { expect, test } from "vitest";
import { rules, short, styleOf, svelteFiles } from "./cssrules";

const BASELINE = new Set([
  "lib/AiTurn.svelte:.tag.new",
  "lib/AiTurn.svelte:.review .role.has-fix::before",
  "lib/ChangesBox.svelte:.tag.new",
  "lib/Chat.svelte:.long.over",
  "lib/Chat.svelte:.space",
  "lib/Chat.svelte:.secret",
  "lib/Composer.svelte:.notice",
  "lib/Composer.svelte:.mode",
  "lib/ComposerOptions.svelte:.opt.on",
  "lib/ComposerOptions.svelte:.seg label.on",
  "lib/FilePanel.svelte:.tag.new",
  "lib/GitHistory.svelte:.tag.added",
  "lib/GitHistory.svelte:.tag.untracked",
  "lib/GitHistory.svelte:.tag.local",
  "lib/GitHistory.svelte:.dot.local",
  "lib/GitHistory.svelte:.handoff",
  "lib/GitReviews.svelte:.st.open",
  "lib/RevertBox.svelte:.tag.new",
  "lib/RightPanel.svelte:.ib.dot::after",
  "lib/RunPanel.svelte:.prep",
  "lib/Settings.svelte:.bar i.warn",
  "lib/Settings.svelte:.notice",
  "lib/Sidebar.svelte:.update",
  "lib/StartPane.svelte:.steps li::before",
  "lib/StatusPanel.svelte:.fill",
  "lib/StatusPanel.svelte:.note",
  "lib/Switch.svelte:.sw.on",
  "lib/UsageBar.svelte:i.warn",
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
