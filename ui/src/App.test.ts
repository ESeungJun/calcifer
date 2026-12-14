import { afterEach, expect, test } from "vitest";
import { render, screen, cleanup } from "@testing-library/svelte";
import { mockIPC, clearMocks } from "@tauri-apps/api/mocks";
import App from "./App.svelte";

afterEach(() => {
  cleanup();
  clearMocks();
});

test("Rust 가 알려 준 버전을 왼쪽 아래에 보인다", async () => {
  mockIPC((cmd) => (cmd === "app_info" ? { version: "2.0.0", data_dir: null } : undefined));
  render(App);
  expect(await screen.findByText("Moru 2.0.0")).toBeTruthy();
});

test("Rust 명령이 실패해도 창은 뜬다", async () => {
  mockIPC(() => {
    throw new Error("없음");
  });
  render(App);
  expect(screen.getByText("무엇을 도와드릴까요?")).toBeTruthy();
  await new Promise((r) => setTimeout(r, 0)); // 실패한 명령의 처리가 끝나기를 기다림
  expect(screen.getByTestId("version").textContent).toBe("Moru");
});
