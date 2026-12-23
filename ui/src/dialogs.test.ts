// 창 상자는 공용 부품 한 곳에서만 만든다(이슈 427, RULES 21). 덮개·초점·Esc 를 화면마다 베껴 쓰면 빠지는 곳이 생긴다.
import { expect, test } from "vitest";

const files = import.meta.glob("./**/*.svelte", { query: "?raw", import: "default", eager: true }) as Record<string, string>;
/** 화면을 덮는 창을 직접 그려도 되는 곳 */
// 사진 크게 보기는 상자 없는 덮개. 초점은 같은 modal 을 쓴다
const OK = ["./lib/Dialog.svelte", "./lib/Thumb.svelte"];
const PANEL = "./lib/RightPanel.svelte";
/** 화면을 덮지 않고 버튼 옆에 뜨는 작은 상자 */
const SMALL = ["./lib/ComposerOptions.svelte", "./lib/StartPane.svelte", "./lib/UsageBar.svelte"];

const own = (what: RegExp) => Object.keys(files).filter((f) => what.test(files[f]) && !OK.includes(f)).sort();

test("화면을 덮는 창은 Dialog.svelte 로만 만들고, 직접 그린 곳도 공용 초점 처리를 쓴다", () => {
  expect(Object.keys(files).length).toBeGreaterThan(30);
  expect(own(/aria-modal|role="alertdialog"|class="veil"|position:\s*fixed;\s*inset:\s*0/), "Dialog.svelte 로 감싸 주세요").toEqual([PANEL]);
  expect(own(/role="dialog"/), "화면을 덮으면 Dialog.svelte 로 감싸 주세요").toEqual(SMALL);
  for (const f of OK) expect(files[f], f).toMatch(/use:modal=/);
});

test("확인 상자의 '예'에는 처음 초점을 두지 않는다: 이어 친 Enter 가 허락이 된다", () => {
  const yes = files["./App.svelte"].match(/<button[^>]*onclick=\{[^}]*ui\.answer\(true\)\}/)?.[0];
  expect(yes).toBeTruthy();
  expect(yes).not.toContain("data-first");
});

test("오른쪽 패널은 좁은 창에서만 대화를 덮는 옆 칸이다(이슈 483): 공용 초점 처리의 옆 칸 방식을 쓰고, 그 밖의 덮개는 그리지 않는다", () => {
  expect(files[PANEL]).toMatch(/modal\(box, shut, true\)/);
  expect(files[PANEL].match(/class="veil"/g)).toHaveLength(1);
  expect(files[PANEL]).toMatch(/\{#if overlay\}[^\n]*class="veil"/);
  expect(files[PANEL]).not.toMatch(/aria-modal|alertdialog|position:\s*fixed/);
});
