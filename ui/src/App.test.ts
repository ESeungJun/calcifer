import { afterEach, expect, test } from "vitest";
import { render, screen, cleanup, fireEvent } from "@testing-library/svelte";
import { mockIPC, clearMocks } from "@tauri-apps/api/mocks";
import App from "./App.svelte";
import Composer from "./lib/Composer.svelte";
import GitReviews from "./lib/GitReviews.svelte";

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

test("왼쪽 목록 ⋯ 메뉴의 '결과 공유'가 대화 목록을 보는 중에도 공유 창을 연다(2회차 리뷰)", async () => {
  const row = { id: "a", folder: "/x/카페", folder_name: "카페", title: "메뉴판", status: "idle" };
  mockIPC((cmd) => {
    if (cmd === "list") return [row];
    if (cmd === "share_list") return { files: [], skipped: 0, truncated: false };
    return undefined;
  });
  render(App);
  await fireEvent.click(await screen.findByRole("button", { name: "메뉴판 메뉴" }));
  await fireEvent.click(screen.getByRole("menuitem", { name: "결과 공유" }));
  expect(await screen.findByRole("dialog", { name: "결과 공유" })).toBeTruthy();
});

test("설정을 열면 칠해진 탭도 '설정' 하나뿐이다(새 대화 탭이 함께 있어도)", async () => {
  const row = { id: "a", folder: "/x/카페", folder_name: "카페", title: "새 대화", status: "idle" };
  mockIPC((cmd) => (cmd === "list" ? [row] : undefined));
  render(App);
  await screen.findByRole("button", { name: "새 대화 메뉴" });
  await fireEvent.click(screen.getByTitle("새 대화 (⌘N)"));
  await tick();
  await fireEvent.click(screen.getByRole("button", { name: "설정" }));
  await tick();
  const on = [...document.querySelectorAll(".tab.on")].map((t) => t.textContent?.trim());
  expect(on).toEqual(["설정"]);
  expect(screen.getByRole("tab", { selected: true }).textContent).toContain("설정");
});

test("목록 줄에 진행·확인 대기·새 답·실패 아이콘이 상태마다 뜻과 함께 나온다(이슈 105)", async () => {
  const rows = [
    { id: "r", folder: "/x/a", folder_name: "a", title: "도는 중", status: "running" },
    { id: "w", folder: "/x/a", folder_name: "a", title: "기다림", status: "waiting" },
    { id: "u", folder: "/x/a", folder_name: "a", title: "새 답", status: "unread" },
    { id: "f", folder: "/x/a", folder_name: "a", title: "실패", status: "failed" },
  ];
  mockIPC((cmd) => (cmd === "list" ? rows : undefined));
  render(App);
  for (const name of ["요청을 처리하는 중이에요", "변경을 시작할지 확인해 주세요", "새 답이 왔어요. 열면 사라져요", "끝나지 못했어요. 열어서 이유를 봐 주세요"]) {
    expect((await screen.findAllByRole("img", { name })).length).toBeGreaterThan(0);
  }
});

test("검토 요청 칸은 gh 가 없거나 로그인 안 됐을 때 이유와 할 일을 보여 준다(이슈 111)", () => {
  const { unmount } = render(GitReviews, { props: { prs: { state: "no_gh", items: [], detail: null }, branch: "main" } });
  expect(screen.getByText("GitHub 연결 프로그램(gh)이 필요해요")).toBeTruthy();
  unmount();
  render(GitReviews, { props: { prs: { state: "logged_out", items: [], detail: null }, branch: "main" } });
  expect(screen.getByText("GitHub 에 로그인해 주세요")).toBeTruthy();
  expect(screen.getByText(/gh auth login/)).toBeTruthy();
});
