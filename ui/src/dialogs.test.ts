// 창 상자는 공용 부품 한 곳에서만 만든다(이슈 427, RULES 21). 덮개·초점·Esc 를 화면마다 베껴 쓰면 빠지는 곳이 생긴다.
import { expect, test } from "vitest";

const files = import.meta.glob("./**/*.svelte", { query: "?raw", import: "default", eager: true }) as Record<string, string>;
/** 화면을 덮는 창을 직접 그려도 되는 곳 */
const OK = ["./lib/Dialog.svelte", "./lib/Thumb.svelte"]; // 사진 크게 보기는 상자 없는 덮개. 초점은 같은 modal 을 쓴다

test("화면을 덮는 창은 Dialog.svelte 로만 만들고, 직접 그린 곳도 공용 초점 처리를 쓴다", () => {
  expect(Object.keys(files).length).toBeGreaterThan(30);
  const own = Object.keys(files).filter((f) => /aria-modal|role="alertdialog"|class="veil"|position: fixed; inset: 0/.test(files[f]));
  expect(own.filter((f) => !OK.includes(f)), "Dialog.svelte 로 감싸 주세요").toEqual([]);
  for (const f of OK) expect(files[f], f).toContain("use:modal=");
});
