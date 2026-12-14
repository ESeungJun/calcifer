import { afterEach, expect, test } from "vitest";
import { render, screen, cleanup, fireEvent } from "@testing-library/svelte";
import { mockIPC, clearMocks } from "@tauri-apps/api/mocks";
import App from "./App.svelte";
import Composer from "./lib/Composer.svelte";

afterEach(() => {
  cleanup();
  clearMocks();
});

const tick = () => new Promise((r) => setTimeout(r, 0));

test("Rust 가 알려 준 버전을 왼쪽 아래에 보인다", async () => {
  mockIPC((cmd) => (cmd === "app_info" ? { version: "2.0.0", data_dir: null } : undefined));
  render(App);
  expect(await screen.findByText("Moru 2.0.0")).toBeTruthy();
});

test("대화가 없으면 폴더를 고르는 시작 화면이 뜬다(명령이 실패해도)", async () => {
  mockIPC(() => {
    throw new Error("없음");
  });
  render(App);
  expect(await screen.findByText("어느 폴더에서 일할까요?")).toBeTruthy();
  expect(screen.getByRole("button", { name: "폴더 고르기" })).toBeTruthy();
});

function composer(sent: string[]) {
  mockIPC((cmd) => {
    if (cmd === "readiness") return "ready";
    if (cmd === "models") return [{ label: "기본 모델", value: null }];
    return undefined;
  });
  render(Composer, {
    id: "a",
    busy: false,
    onsend: async (text: string) => {
      sent.push(text);
      return true;
    },
    onstop: () => {},
  });
  return screen.getByLabelText("요청 입력") as HTMLTextAreaElement;
}

test("Enter 로 보내고 Shift+Enter 는 줄을 바꾼다(#95)", async () => {
  const sent: string[] = [];
  const box = composer(sent);
  await tick();
  await fireEvent.input(box, { target: { value: "메뉴판 만들어 줘" } });
  await fireEvent.keyDown(box, { key: "Enter", shiftKey: true });
  expect(sent).toEqual([]);
  await fireEvent.keyDown(box, { key: "Enter" });
  await tick();
  expect(sent).toEqual(["메뉴판 만들어 줘"]);
  expect(box.value).toBe("");
});

test("한글 조합 중 Enter 는 보내지 않는다", async () => {
  const sent: string[] = [];
  const box = composer(sent);
  await tick();
  await fireEvent.input(box, { target: { value: "안녕" } });
  await fireEvent.keyDown(box, { key: "Enter", isComposing: true });
  await fireEvent.keyDown(box, { key: "Enter", keyCode: 229 });
  await tick();
  expect(sent).toEqual([]);
});
