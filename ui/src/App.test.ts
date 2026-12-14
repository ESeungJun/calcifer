import { afterEach, expect, test } from "vitest";
import { render, screen, cleanup, fireEvent, waitFor } from "@testing-library/svelte";
import { mockIPC, clearMocks } from "@tauri-apps/api/mocks";
import App from "./App.svelte";
import Composer from "./lib/Composer.svelte";
import GitReviews from "./lib/GitReviews.svelte";
import { ui } from "./lib/store.svelte";

afterEach(() => {
  cleanup();
  clearMocks();
  // 화면 상태 저장소는 모듈 하나라 앞 시험에서 연 탭·설정이 다음 시험에 남는다
  ui.tabs = [];
  ui.active = null;
  ui.lastChat = null;
  ui.startFolder = null;
  ui.settingsPage = "general";
  ui.rows = [];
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

// 2.0 판 완료 기준(#94·#99): 1.x 화면 시험(test_screen)이 하던 확인을 옮겼어요
function view(kind: string, body: string, html: string | null = null) {
  return { kind, title: "", body, html, meta: "", files: [], log: null, head: "", changes: [], more: "" };
}
function chat(id: string, title: string, messages: unknown[]) {
  return {
    id, folder: "/x/카페", folder_name: "카페", folder_ok: true, title, draft: "", attaching: [],
    messages, live: null, can_revert: false, marks: [[], []],
  };
}

test("AI 답은 왼쪽 말풍선에 서식대로 보이고 마크다운 기호가 글자로 남지 않는다(이슈 94)", async () => {
  const answer = view(
    "answer",
    "**오늘** 메뉴\n|이름|\n|---|\n|라떼|",
    "<p><strong>오늘</strong> 메뉴</p><table><thead><tr><th>이름</th></tr></thead><tbody><tr><td>라떼</td></tr></tbody></table>",
  );
  mockIPC((cmd) => {
    if (cmd === "list") return [{ id: "a", folder: "/x/카페", folder_name: "카페", title: "메뉴판", status: "idle" }];
    if (cmd === "conversation") return chat("a", "메뉴판", [view("mine", "표로 정리해 줘"), answer]);
    return undefined;
  });
  render(App);
  await fireEvent.click(await screen.findByRole("button", { name: "메뉴판" }));
  const cell = await screen.findByText("라떼");
  const bubble = cell.closest(".ai");
  expect(bubble, "AI 답은 .ai 말풍선 안에 있어요").toBeTruthy();
  expect(bubble!.querySelector("table")).toBeTruthy();
  expect(bubble!.querySelector("strong")?.textContent).toBe("오늘");
  expect(document.body.textContent).not.toContain("**");
  expect(document.body.textContent).not.toContain("|---|");
  expect(screen.getByText("표로 정리해 줘").closest(".ai"), "내 요청은 AI 말풍선이 아니에요").toBeNull();
});

test("대화를 열면 위쪽 탭이 생기고 눌러 오가고 닫을 수 있다(이슈 99)", async () => {
  const rows = [
    { id: "a", folder: "/x/카페", folder_name: "카페", title: "메뉴판", status: "idle" },
    { id: "b", folder: "/x/카페", folder_name: "카페", title: "가격표", status: "idle" },
  ];
  mockIPC((cmd, args) => {
    if (cmd === "list") return rows;
    if (cmd === "conversation") {
      const id = (args as { id: string }).id;
      return chat(id, id === "a" ? "메뉴판" : "가격표", []);
    }
    return undefined;
  });
  render(App);
  await fireEvent.click(await screen.findByRole("button", { name: "메뉴판" }));
  await tick();
  await fireEvent.click(screen.getByRole("button", { name: "가격표" }));
  await tick();
  const titles = () => screen.getAllByRole("tab").map((t) => t.getAttribute("title"));
  expect(titles()).toEqual(expect.arrayContaining(["메뉴판", "가격표"]));
  expect(screen.getByRole("tab", { selected: true }).getAttribute("title")).toBe("가격표");
  await fireEvent.click(screen.getAllByRole("tab").find((t) => t.getAttribute("title") === "메뉴판")!);
  await tick();
  expect(screen.getByRole("tab", { selected: true }).getAttribute("title")).toBe("메뉴판");
  await fireEvent.click(screen.getByRole("button", { name: "가격표 탭 닫기" }));
  await tick();
  expect(titles()).not.toContain("가격표");
});

test("설정은 새 창 없이 대화 자리에 페이지로 열리고 왼쪽 패널이 설정 메뉴로 바뀐다(이슈 99)", async () => {
  mockIPC((cmd) => (cmd === "list" ? [] : undefined));
  render(App);
  await waitFor(() => expect(ui.active).toBe("start")); // 첫 불러오기가 시작 화면을 연 뒤에 누른다
  await fireEvent.click(screen.getByRole("button", { name: "설정" }));
  await tick();
  expect(await screen.findByRole("navigation", { name: "설정 메뉴" })).toBeTruthy();
  expect(screen.queryByRole("navigation", { name: "대화 목록" })).toBeNull();
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("알림 설정: 설정 › 일반에 알림 스위치 두 개와 시험 알림 단추가 있고, 끄면 저장한다(이슈 122)", async () => {
  const calls: { cmd: string; args: unknown }[] = [];
  mockIPC((cmd, args) => {
    calls.push({ cmd, args });
    return cmd === "list" ? [] : undefined;
  });
  render(App);
  await waitFor(() => expect(ui.active).toBe("start"));
  await fireEvent.click(screen.getByRole("button", { name: "설정" }));
  const done = await screen.findByRole("switch", { name: "답이 끝나면 알림" });
  expect(screen.getByRole("switch", { name: "확인이 필요하면 알림" })).toBeTruthy();
  await fireEvent.click(done);
  await tick();
  expect(calls.some((c) => c.cmd === "set_pref" && JSON.stringify(c.args).includes("notify_done"))).toBe(true);
  await fireEvent.click(screen.getByRole("button", { name: "시험 알림 보내기" }));
  await tick();
  expect(calls.some((c) => c.cmd === "notify_test")).toBe(true);
});
