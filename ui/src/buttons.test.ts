// 단추 모양은 base.css 의 공용 .btn 한 곳에서만 정한다(이슈 431, RULES 19).
// 화면 코드의 .btn 규칙에 색·테두리·그림자·글자·투명도를 다시 적으면 화면마다 모양이 갈라진다. 크기도 base.css 의 셋(보통·.s·.l)만 쓴다(이슈 483). 화면은 놓는 자리(flex·margin·width)만 정한다.
import { join } from "node:path";
import { expect, test } from "vitest";
import { rules, short, styleOf, svelteFiles } from "./cssrules";

// 모양 속성: 접두어로 본다(border-top·background-image·font-weight 도 포함). 크기(padding·높이·글자 크기)도 화면마다 달라 여섯 가지가 됐던 것이라 함께 막는다(이슈 483)
const LOOK = /^(background|border|box-shadow|color|opacity|outline|font|padding|height|min-height|line-height)/;
// 위험 단추(지우기 등)의 빨간 글자는 화면이 정하는 뜻이라 둔다
const ALLOW = new Set([".btn.danger|color"]);
// 공용 단추가 아닌데 주 행동 색을 일부러 쓰는 곳: 입력창·묻는 상자의 둥근 보내기 단추
const ACTION_ALLOW = new Set(["lib/Composer.svelte:.send", "lib/DecideBox.svelte:.send"]);

/** 선택자가 마지막으로 가리키는 요소(결합자 뒤 조각)에 .btn 클래스가 붙어 있으면 그 조각을 돌려준다 */
function btnTarget(sel: string): string | null {
  const last = sel.replace(/:global\(([^)]*)\)/g, "$1").split(/\s*[\s>+~]\s*/).pop() ?? "";
  return /\.btn(?![\w-])/.test(last) ? last : null;
}

/** 화면 코드에서 .btn 단추를 꾸미는 모양 선언을 찾는다 */
export function btnLooks(css: string): string[] {
  const found: string[] = [];
  for (const [sel, body] of rules(css)) {
    const last = btnTarget(sel);
    if (!last) continue;
    const key = last.replace(/[:[].*$/, "");
    for (const decl of body.split(";")) {
      const prop = decl.split(":")[0].trim().toLowerCase();
      if (LOOK.test(prop) && !ALLOW.has(`${key}|${prop}`)) found.push(`${sel} { ${decl.trim()} }`);
    }
  }
  return found;
}

/** 주 행동 불꽃색(--action)을 배경으로 칠하는 규칙의 선택자를 찾는다(먹색 --primary 는 알림·고른 칸 표시 색이라 뺀다) */
export function actionFills(css: string): string[] {
  return rules(css)
    .filter(([, body]) => /background(-color)?\s*:\s*var\(--action(-hover)?\)/.test(body))
    .map(([sel]) => sel);
}

test("검사기가 화면 코드의 단추 모양 덮어쓰기를 찾는다", () => {
  expect(btnLooks(".btn { flex: none; margin-top: 4px; width: 100%; white-space: nowrap; }")).toEqual([]);
  expect(btnLooks(".btn { padding: 6px 12px; border-radius: 4px; }")).toHaveLength(2);
  expect(btnLooks(".btn { min-height: 30px; font-size: var(--fs-body); }")).toHaveLength(2);
  expect(btnLooks(".btn.danger { color: var(--danger); }")).toEqual([]);
  expect(btnLooks(".btnrow { background: red; }")).toEqual([]);
  expect(btnLooks(".row .btn:hover { background: var(--surface-hover); }")).toHaveLength(1);
  expect(btnLooks(".btn.primary { background: var(--primary); border-color: var(--primary); }")).toHaveLength(2);
  // 리뷰에서 놓친 형식(이슈 431 코드 리뷰)
  expect(btnLooks(".primary.btn { background: red; }")).toHaveLength(1);
  expect(btnLooks("button.btn { color: red; }")).toHaveLength(1);
  expect(btnLooks(".row>.btn { border-top: 1px solid; }")).toHaveLength(1);
  expect(btnLooks(".btn+.btn { BACKGROUND-IMAGE: none; }")).toHaveLength(1);
  expect(btnLooks(":global(.btn) { box-shadow: none; }")).toHaveLength(1);
  expect(btnLooks(".btn[disabled] { opacity: .5; }")).toHaveLength(1);
  expect(btnLooks(".btn:disabled, .link:disabled { opacity: .55; }")).toHaveLength(1);
  expect(btnLooks(".btn { align-self: flex-start; font: inherit; }")).toHaveLength(1);
  expect(btnLooks("@media (max-width: 600px) { .btn{color:red} }")).toHaveLength(1);
  expect(btnLooks(".btn .icon { color: red; }")).toEqual([]);
  expect(actionFills(".primary { background: var(--action); }")).toEqual([".primary"]);
  expect(actionFills(".toast { background: var(--primary); }")).toEqual([]);
  expect(actionFills(".send { background: var(--action); } .x { background: var(--surface); }")).toEqual([".send"]);
});

const files = svelteFiles(join(__dirname));

test("화면 코드는 단추 색·테두리·그림자·글자를 다시 정하지 않는다", () => {
  expect(files.length).toBeGreaterThan(30); // 화면 파일을 실제로 읽었는지
  const bad = files.flatMap((f) => btnLooks(styleOf(f)).map((x) => `${short(f)}: ${x}`));
  expect(bad, "base.css 의 공용 .btn·.primary·.ghost 와 크기 .s·.l 을 쓰고 놓는 자리만 정하세요").toEqual([]);
});

test("주 행동 색 단추는 공용 .btn.primary 로만 만든다(정해 둔 보내기 단추 빼고)", () => {
  const bad = files.flatMap((f) =>
    actionFills(styleOf(f)).map((sel) => `${short(f)}:${sel.replace(/:.*$/, "")}`).filter((k) => !ACTION_ALLOW.has(k)),
  );
  expect(bad, "따로 칠한 주 행동 단추는 class=\"btn primary\" 로 바꾸세요").toEqual([]);
});
