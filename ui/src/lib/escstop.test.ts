import { expect, test } from "vitest";
import { escFree, escStops } from "./escstop";

const key = (init: KeyboardEventInit) => new KeyboardEvent("keydown", { cancelable: true, ...init });

test("Esc 로 멈추기: 지금 보는 대화가 일하는 중일 때만, 창이 열려 있거나 다른 것이 Esc 를 썼으면 멈추지 않는다(이슈 326)", () => {
  expect(escStops(key({ key: "Escape" }), true, true)).toBe(true);
  expect(escStops(key({ key: "Escape" }), false, true)).toBe(false); // 일하는 중이 아님
  expect(escStops(key({ key: "Escape" }), true, false)).toBe(false); // 다른 탭의 대화
  expect(escStops(key({ key: "a" }), true, true)).toBe(false);
  expect(escStops(key({ key: "Escape", shiftKey: true }), true, true)).toBe(false);
  const used = key({ key: "Escape" });
  used.preventDefault();
  expect(escStops(used, true, true)).toBe(false);
  const dialog = document.createElement("div");
  dialog.setAttribute("role", "dialog");
  document.body.append(dialog);
  expect(escStops(key({ key: "Escape" }), true, true)).toBe(false);
  dialog.remove();
});

test("Esc 를 달리 쓸 곳이 있으면(떠 있는 창·메뉴, 요청 입력창이 아닌 입력 칸) 멈추기로 보지 않는다(이슈 338)", () => {
  const at = (el: Element) => {
    let free = false;
    el.addEventListener("keydown", (e) => (free = escFree(e as KeyboardEvent)), { once: true });
    el.dispatchEvent(key({ key: "Escape", bubbles: true }));
    return free;
  };
  expect(at(document.body)).toBe(true);
  expect(escFree(key({ key: "Escape", repeat: true }))).toBe(false); // 길게 눌러 되풀이된 입력
  const rename = document.createElement("input");
  const ask = document.createElement("textarea");
  ask.setAttribute("data-esc-stop", "");
  document.body.append(rename, ask);
  expect(at(rename)).toBe(false); // 이름 바꾸기 칸의 Esc 는 그 칸의 취소
  expect(at(ask)).toBe(true); // 요청 입력창에서는 멈춘다
  const menu = document.createElement("div");
  menu.setAttribute("role", "menu");
  document.body.append(menu);
  expect(at(document.body)).toBe(false); // 메뉴가 떠 있으면 메뉴를 닫는 Esc
  expect(at(ask)).toBe(false);
  for (const el of [rename, ask, menu]) el.remove();
});
