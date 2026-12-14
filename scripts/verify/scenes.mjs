// 화면 밖 캡처(pnpm shots)의 장면 목록(#125).
// 대화 자료는 scenes/base.json(진짜 엔진이 만든 list·conversation 답, examples/scene_dump.rs)을 쓰고,
// 장면마다 필요한 상태만 덧씌운다. 나머지 명령의 답은 defaults 에 엔진과 같은 모양으로 둔다.
import { readFileSync } from "node:fs";

const base = JSON.parse(readFileSync(new URL("./scenes/base.json", import.meta.url), "utf8"));
const ids = base.list.map((r) => r.id);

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
    name: "설정-일반",
    prefs: { theme: "light", tabs: ["settings"] },
  },
  {
    // 설정 › 일반을 맨 아래까지 내린 모습(알림 칸 #122, 창을 닫을 때 칸 #155)
    name: "설정-일반-아래",
    prefs: { theme: "light", tabs: ["settings"] },
    act: (page) =>
      page.evaluate(() => {
        for (const el of document.querySelectorAll("*")) if (el.scrollHeight > el.clientHeight + 4) el.scrollTop = el.scrollHeight;
      }),
  },
];

export function dataFor(scene) {
  return {
    list: scene.list ?? base.list,
    conversations: { ...base.conversations, ...(scene.conversations ?? {}) },
    prefs: scene.prefs ?? {},
  };
}
