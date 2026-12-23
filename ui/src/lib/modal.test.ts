import { afterEach, expect, test, vi } from "vitest";
import { covered, modal, onTop } from "./modal";
import { BLOCKS, OVERLAY } from "./escstop";

const made: { destroy: () => void }[] = [];
afterEach(() => {
  made.splice(0).forEach((m) => m.destroy());
  document.body.innerHTML = "";
});

function box(html: string, role = "dialog") {
  const el = document.body.appendChild(document.createElement("div"));
  el.setAttribute("role", role);
  el.tabIndex = -1;
  el.innerHTML = html;
  const esc = vi.fn();
  const m = modal(el, esc);
  made.push(m);
  const close = () => {
    made.splice(made.indexOf(m), 1);
    el.remove();
    m.destroy();
  };
  return { el, esc, close };
}
function key(k: string, more: KeyboardEventInit = {}) {
  const e = new KeyboardEvent("keydown", { key: k, bubbles: true, cancelable: true, ...more });
  document.activeElement!.dispatchEvent(e);
  return e;
}
const at = () => document.activeElement?.id;

test("Tab: 라디오 묶음은 고른 것 하나만 지나고, 못 쓰는 버튼은 건너뛴다", () => {
  box(`<button id="a"></button><input type="radio" name="n" id="r1"><input type="radio" name="n" id="r2" checked><button disabled id="x"></button><button id="b"></button>`);
  const seen = [1, 2, 3, 4].map(() => (key("Tab"), at()));
  expect(seen).toEqual(["a", "r2", "b", "a"]);
  key("Tab", { shiftKey: true });
  expect(at()).toBe("b");
});

test("길게 누른 Enter 는 새로 뜬 창의 버튼을 누르지 않고, 한글 조합 중 Esc 는 창을 닫지 않는다", () => {
  const w = box(`<button id="yes" data-first></button><textarea id="t"></textarea>`);
  expect(at()).toBe("yes");
  expect(key("Enter", { repeat: true }).defaultPrevented).toBe(true);
  expect(key("Enter").defaultPrevented).toBe(false);
  key("Escape", { keyCode: 229 } as KeyboardEventInit);
  key("Escape", { isComposing: true });
  expect(w.esc).not.toHaveBeenCalled();
  expect(key("Escape").defaultPrevented, "맥 전체 화면이 풀리지 않게").toBe(true);
  expect(w.esc).toHaveBeenCalledTimes(1);
});

test("확인 상자가 떠 있는 동안 열린 창은 그 아래에 놓이고, 초점과 키를 가져가지 않는다", () => {
  document.body.innerHTML = `<button id="opener"></button>`;
  document.getElementById("opener")!.focus();
  const ask = box("", "alertdialog");
  const low = box(`<textarea id="t" data-first></textarea>`);
  expect(document.activeElement).toBe(ask.el);
  expect(onTop(low.el.querySelector("textarea"))).toBe(false);
  key("Escape");
  expect([ask.esc.mock.calls.length, low.esc.mock.calls.length]).toEqual([1, 0]);
  ask.close();
  expect(document.activeElement).toBe(low.el);
  low.close();
  expect(at()).toBe("opener");
  expect(covered()).toBe(false);
});

test("아래 창이 먼저 닫혀도 처음 연 버튼으로 돌아가고, 닫으며 옮긴 초점은 그대로 둔다", () => {
  document.body.innerHTML = `<button id="opener"></button><textarea id="chat"></textarea>`;
  document.getElementById("opener")!.focus();
  const low = box(`<textarea id="t" data-first></textarea>`);
  const ask = box("", "alertdialog");
  low.close();
  expect(document.activeElement, "위 창이 초점을 지킨다").toBe(ask.el);
  ask.close();
  expect(at()).toBe("opener");

  const one = box("");
  document.getElementById("chat")!.focus();
  one.close();
  expect(at()).toBe("chat");
});

/** 좁은 창의 오른쪽 패널처럼 화면 일부만 덮는 칸(이슈 483) */
function side(html: string) {
  const el = document.body.appendChild(document.createElement("aside"));
  el.setAttribute("role", "dialog");
  el.dataset.side = "true";
  el.tabIndex = -1;
  el.innerHTML = html;
  const esc = vi.fn();
  made.push(modal(el, esc, true));
  return { el, esc };
}

test("옆 칸: 초점이 칸 밖(왼쪽 목록)에 있거나 다른 메뉴가 떠 있으면 Esc·Tab 을 받지 않는다", () => {
  const out = document.body.appendChild(document.createElement("input"));
  const { el, esc } = side(`<button id="p"></button>`);
  out.focus();
  expect(key("Escape").defaultPrevented).toBe(false);
  expect(key("Tab").defaultPrevented).toBe(false);
  expect(esc).not.toHaveBeenCalled();
  out.blur();
  const menu = document.body.appendChild(document.createElement("div"));
  menu.setAttribute("role", "menu");
  key("Escape");
  expect(esc, "메뉴의 Esc").not.toHaveBeenCalled();
  menu.remove();
  key("Escape");
  expect(esc, "맥 WebKit 은 눌린 버튼에 초점을 주지 않아 body 일 때도 받는다").toHaveBeenCalledTimes(1);
  el.focus();
  key("Escape");
  expect(esc).toHaveBeenCalledTimes(2);
});

test("옆 칸: 글 칸의 첫 Esc 는 칸에서 나오기만 한다. 그 Esc 로 글 칸이 먼저 사라져도 같다", () => {
  const { el, esc } = side(`<input id="a"><input id="b">`);
  document.getElementById("a")!.focus();
  key("Escape");
  expect(document.activeElement).toBe(el);
  const b = document.getElementById("b")!;
  b.addEventListener("keydown", () => b.remove());
  b.focus();
  key("Escape");
  expect(esc, "새 시도 이름 칸처럼 Esc 로 사라지는 칸").not.toHaveBeenCalled();
  key("Escape");
  expect(esc).toHaveBeenCalledTimes(1);
});

test("옆 칸은 늘 다른 창 아래다: 창이 떠 있을 때 생겨도 초점과 Esc 를 빼앗지 않고, 창 단축키는 막지 않는다", () => {
  const top = box(`<button id="t" data-first></button>`);
  const { esc } = side(`<button id="p"></button>`);
  expect(at()).toBe("t");
  key("Escape");
  expect(top.esc).toHaveBeenCalledTimes(1);
  expect(esc).not.toHaveBeenCalled();
  expect(document.querySelector(BLOCKS)).toBe(top.el);
  top.close();
  expect(document.querySelector(BLOCKS)).toBeNull();
  expect(document.querySelector(OVERLAY)).not.toBeNull();
});

test("Tab 은 화살표로 옮기는 묶음에서 지금 것 하나만 지난다", () => {
  box(`<button role="tab" id="t1" tabindex="0"></button><button role="tab" id="t2" tabindex="-1"></button><button id="c"></button>`);
  expect([1, 2, 3].map(() => (key("Tab"), at()))).toEqual(["t1", "c", "t1"]);
});
