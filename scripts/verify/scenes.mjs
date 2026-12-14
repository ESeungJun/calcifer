// 화면 밖 캡처(pnpm shots)의 장면 목록(#125).
// 대화 자료는 scenes/base.json(진짜 엔진이 만든 list·conversation 답, examples/scene_dump.rs)을 쓰고,
// 장면마다 필요한 상태만 덧씌운다. 나머지 명령의 답은 defaults 에 엔진과 같은 모양으로 둔다.
import { readFileSync } from "node:fs";

const base = JSON.parse(readFileSync(new URL("./scenes/base.json", import.meta.url), "utf8"));
const ids = base.list.map((r) => r.id);
// base.json 은 #129 전에 만들어 자리·판 칸이 없다: 엔진과 같은 기본값을 채운다
for (const c of Object.values(base.conversations)) {
  c.messages = c.messages.map((m, i) => ({ versions: 1, at: 0, ...m, index: i }));
}

// 다시 보내기·한도 카드 장면(#129·#120 P1-5): 첫 대화의 내 요청 하나 + 덧붙일 기록
const conv0 = base.conversations[ids[0]];
const mine0 = conv0.messages.find((m) => m.kind === "mine");
const view = (kind, title, body, extra = {}) => ({
  kind, title, body, html: kind === "error" ? `<p>${body.replaceAll("\n", "<br>")}</p>` : null, meta: "", files: [], log: null,
  head: "", changes: [], more: "", versions: 1, at: 0, ...extra,
});
function thread(...rest) {
  const msgs = [{ ...mine0, body: "가게 소개 글을 다듬어 줘" }, ...rest].map((m, i) => ({ ...m, index: i }));
  return { [ids[0]]: { ...conv0, messages: msgs, live: null, can_revert: false } };
}
const limitError = view("error", "요청 확인 실패", "사용량 한도에 걸렸어요. 풀리는 시각에 다시 보내거나 다른 AI 서비스를 골라 주세요.\n\n자세한 내용\nClaude AI usage limit reached");
const in2h = () => Math.floor(Date.now() / 1000) + 2 * 3600 + 600;

export const defaults = {
  app_info: { version: "2.0.0", data_dir: "/Users/me/Library/Application Support/Moru" },
  services: [
    { id: "Claude Code", name: "Claude Code", login: "claude auth login", guide: "https://docs.claude.com/claude-code" },
    { id: "Codex", name: "Codex", login: "codex login", guide: "https://developers.openai.com/codex" },
  ],
  readiness: "ready",
  models: [{ label: "기본 모델", value: null }],
  efforts: ["자동", "보통", "깊게"],
  usage_get: { today: 0, week: 0, week_cost: 0, limits: [] },
  usage_refresh: [],
  update_check: null,
  tree: [],
  git_summary: { state: "no_git", branch: null, upstream: null, ahead: 0, behind: 0, changed: [], commits: [], web: null },
  git_prs: { state: "no_remote", items: [], detail: null },
  memory_get: { on: true, items: [], notice: "" },
  links_get: [],
  ext_list: { items: [], unread: [] },
};

/** 장면: name(파일 이름), prefs(설정), list·conversations(덧씌울 자료), act(page 를 조작할 함수, 없으면 그대로) */
// 목록 줄 둘째 줄(#118): 도는 중·확인 대기·끝남을 한 화면에
function rowStates(list) {
  const now = Math.floor(Date.now() / 1000);
  return list.map((r, i) =>
    i === 0
      ? { ...r, status: "running", live: { stage: "구현", step: 2, steps: 4, started: now - 135 } }
      : i === 1
        ? { ...r, status: "waiting", live: null }
        : { ...r, status: "idle", updated: now - 3 * 3600, live: null },
  );
}

export const scenes = [
  {
    name: "목록-상태",
    prefs: { theme: "light", tabs: [ids[0]] },
    list: rowStates(base.list),
  },
  {
    name: "목록-상태-다크",
    prefs: { theme: "dark", tabs: [ids[0]] },
    list: rowStates(base.list),
  },
  {
    name: "대화-표답",
    prefs: { theme: "light", tabs: [ids[0]] },
  },
  {
    name: "대화-표답-다크",
    prefs: { theme: "dark", tabs: [ids[0]] },
  },
  {
    name: "대화-실패",
    prefs: { theme: "light", tabs: [ids[0]] },
    conversations: thread(view("error", "요청 확인 실패", "실행 실패. 연결이 끊겼어요.")),
  },
  {
    name: "대화-한도",
    prefs: { theme: "light", tabs: [ids[0]] },
    conversations: thread(limitError, view("limit", "한도", JSON.stringify({ service: "Claude Code", resets_at: in2h() }))),
  },
  {
    name: "대화-한도-다크",
    prefs: { theme: "dark", tabs: [ids[0]] },
    conversations: thread(limitError, view("limit", "한도", JSON.stringify({ service: "Claude Code", resets_at: in2h() }))),
  },
  {
    name: "대화-판",
    prefs: { theme: "light", tabs: [ids[0]] },
    conversations: (() => {
      const t = thread(view("answer", "답변", "다듬은 글이에요.", { html: "<p>다듬은 글이에요. 손님이 편하게 머물다 가는 동네 가게예요.</p>" }));
      t[ids[0]].messages[0] = { ...t[ids[0]].messages[0], versions: 2, at: 1 };
      return t;
    })(),
  },
  {
    name: "설정-일반",
    prefs: { theme: "light", tabs: ["settings"] },
  },
  // 웹 검색 켜기·끄기(#127): 설정 › 일반 아래쪽
  {
    name: "설정-웹검색",
    prefs: { theme: "light", tabs: ["settings"] },
    act: async (page) => {
      await page.evaluate(() => document.querySelector("#web-search, .card:last-of-type")?.scrollIntoView({ block: "center" }));
      await page.waitForTimeout(200);
    },
  },
  // 대화 내용 검색(#120 P1-7): '가격' 은 첫 대화 제목에, 셋째 대화 답 안에 있다
  ...["light", "dark"].map((theme) => ({
    name: theme === "dark" ? "목록-검색-다크" : "목록-검색",
    prefs: { theme, tabs: [ids[0]] },
    search: [
      { id: ids[0], index: 0, snippet: "가격표 페이지 만들어 줘", count: 2 },
      { id: ids[2], index: 4, snippet: "메뉴 가격표예요. 이름 가격 설명 아메리카노 4,500원…", count: 1 },
    ],
    act: async (page) => {
      await page.fill('input[aria-label="대화 검색"]', "가격");
      await page.waitForTimeout(500);
    },
  })),
];

export function dataFor(scene) {
  return {
    list: scene.list ?? base.list,
    conversations: { ...base.conversations, ...(scene.conversations ?? {}) },
    prefs: scene.prefs ?? {},
    search: scene.search ?? [],
  };
}
