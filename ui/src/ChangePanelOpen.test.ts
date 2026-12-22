// 오른쪽 '이번 변경' 칸이 저절로 열리는 때와 되돌린 뒤 표시(이슈 431 리뷰)
import { afterEach, beforeEach, expect, test } from "vitest";
import { render, cleanup, waitFor } from "@testing-library/svelte";
import { mockIPC, clearMocks } from "@tauri-apps/api/mocks";
import Chat from "./lib/Chat.svelte";
import { ui } from "./lib/store.svelte";

const v = (kind: string, index: number, more = {}) => ({ kind, title: "", body: kind + index, html: null, meta: "", files: [], log: null, head: "head" + index, changes: [], more: "", index, versions: 1, at: 0, ...more });
const conv = (messages: unknown[]) => ({ id: "c", folder_name: "f", folder: "/f", folder_ok: true, messages, live: null, marks: [[], []], can_revert: false, draft: "", attaching: [], last_card: null, earlier: [] });
let cur: unknown;
beforeEach(() => {
  Object.defineProperty(window, "innerWidth", { value: 1300, configurable: true, writable: true });
  mockIPC((cmd) => (cmd === "conversation" ? cur : undefined));
  ui.prefs = {}; ui.panelAuto.clear(); ui.panelWant = null;
});
afterEach(() => { cleanup(); clearMocks(); });
const wait = () => new Promise((r) => setTimeout(r, 40));
const live = { status: "working", stage: "", step: 0, steps: 0, activities: [], note: "", plan: [], started: 0 };
const go = async (id: string, first: unknown[], next: unknown[], busy = true) => {
  cur = { ...conv(first), live: busy ? live : null };
  render(Chat, { id } as never);
  await wait();
  expect(ui.panelAuto.size, "처음 열 때").toBe(0);
  cur = conv(next);
  ui.onEvent({ id, kind: "messages" });
  await wait();
  return ui.panelAuto.has(id);
};
const two = [v("mine", 0), v("summary", 1), v("mine", 2), v("summary", 3)];
test("새 변경이 끝나면 연다", async () => { expect(await go("n", two.slice(0, 2), two)).toBe(true); });
test("끝났다는 진행 알림이 답보다 먼저 와도 연다(이슈 421)", async () => {
  cur = { ...conv(two.slice(0, 2)), live };
  render(Chat, { id: "e" } as never);
  await wait();
  cur = conv(two);
  mockIPC((cmd) => (cmd === "conversation" ? cur : cmd === "live_now" ? { row: null, live: null } : undefined));
  ui.onEvent({ id: "e", kind: "live" });
  await wait();
  ui.onEvent({ id: "e", kind: "messages" });
  await wait();
  expect(ui.panelAuto.has("e")).toBe(true);
});
test("요약 없는 옛 읽기가 끝났다는 알림보다 늦게 와도 연다(이슈 421 리뷰)", async () => {
  const waiting: ((c: unknown) => void)[] = [];
  let hold = false;
  cur = { ...conv(two.slice(0, 2)), live };
  mockIPC((cmd) => {
    if (cmd === "live_now") return { row: null, live: null };
    if (cmd !== "conversation") return undefined;
    return hold ? new Promise((r) => waiting.push(r)) : cur;
  });
  render(Chat, { id: "g" } as never);
  await wait();
  hold = true;
  ui.onEvent({ id: "g", kind: "messages" });
  await wait();
  ui.onEvent({ id: "g", kind: "messages" });
  await wait();
  ui.onEvent({ id: "g", kind: "live" });
  await wait();
  waiting[0]({ ...conv(two.slice(0, 3)), live });
  await wait();
  waiting.slice(1).forEach((r) => r(conv(two)));
  await wait();
  expect(ui.panelAuto.has("g")).toBe(true);
});
test("다시 보내기로 요약이 줄면 열지 않아야 한다", async () => { expect(await go("r", two, [...two.slice(0, 2), v("mine", 2, { versions: 2, at: 1 })])).toBe(false); });
test("앞 판으로 바꿔 요약 자리가 늘어도 열지 않아야 한다", async () => { expect(await go("s", [v("mine", 0, { versions: 2, at: 1 }), v("answer", 1)], [v("mine", 0, { versions: 2, at: 0 }), v("answer", 1), v("summary", 2)], false)).toBe(false); });
test("다른 대화 B 에서 닫아도 A 가 '닫은 대화'가 되지 않아야 한다", () => {
  ui.openChanges(1300, "A"); ui.active = "B";
  ui.setPanel(1300, true);  // B 에서 직접 엶
  ui.setPanel(1300, false); // B 에서 닫음
  ui.openChanges(1300, "A");
  expect(ui.panelShown(1300, "A")).toBe(true);
});
test("한 파일만 되돌리면 남은 파일 미리보기는 남아야 한다", async () => {
  ui.prefs = { files_open: true } as never;
  cur = { ...conv([v("mine", 0), v("summary", 1, { files: [{ path: "index.html", name: "index.html", image: false, page: true }] }), v("revert", 2, { body: "고른 파일 1개를 변경 전으로 되돌렸어요. 나머지 변경은 그대로예요." })]), last_card: 1 };
  const r = render(Chat, { id: "p" } as never);
  await waitFor(() => expect(r.container.querySelector(".cp")).toBeTruthy());
  expect(r.container.querySelector(".cp")!.textContent).toContain("index.html 미리보기");
});
