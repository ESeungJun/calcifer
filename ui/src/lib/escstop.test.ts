import { expect, test } from "vitest";
import { escStops } from "./escstop";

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
