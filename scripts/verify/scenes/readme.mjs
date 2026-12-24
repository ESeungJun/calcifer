// README 그림과 데모 영상에 쓰는 장면(이슈 477). 한 요청이 계획 → 진행 → 결과 → 바뀐 내용으로 이어지고, 모두 지어낸 자료다.
//   pnpm shots README --size 1200x750
// 화면 글은 앱의 번역을 그대로 쓰고, 대화 내용만 여기서 두 말로 적는다.
const TEXT = {
  ko: {
    folder: "카페 홈페이지", title: "겨울 메뉴 넣기",
    ask: "홈페이지에 겨울 메뉴를 넣고, 가격은 표로 정리해 줘",
    plan: ["메뉴 칸에 생강차와 군고구마 라테를 넣어요.", "문장 안에 있던 가격을 표로 옮겨요.", "쓰지 않는 여름 메뉴 파일을 지워요."],
    old: "여름 메뉴.html", done: "겨울 메뉴 두 가지를 넣고, 가격을 표로 정리했어요.", head: "바뀐 파일 2개",
    acts: [["읽기", "index.html"], ["읽기", "여름 메뉴.html"], ["수정", "index.html"]], stage: "구현", steps: ["구현", "보안 검토"],
    from: "라테는 5천 원이에요.", to: "라테 5,000원", add: ["생강차 6,000원", "군고구마 라테 6,500원"],
    rest: [["카페 홈페이지", "예약 안내 글 다듬기", "unread"], ["매출 정리", "12월 매출을 표로 모으기", "running"], ["매출 정리", "지난달과 비교하기", "idle"], ["인스타 글", "주말 이벤트 소개 글 세 가지", "idle"]],
    see: "바뀐 내용 보기", tools: "도구 연결",
    links: [["Notion", "npx -y @notionhq/notion-mcp-server", ["페이지 찾기", "페이지 읽기", "새 페이지 만들기"], "붙여 넣은 설정"], ["Google Drive", "드라이브 파일을 찾고 읽어요", [], "붙여 넣은 설정"]], key: "열쇠",
  },
  en: {
    folder: "Cafe website", title: "Add winter menu",
    ask: "Add our winter menu to the website and put the prices in a table",
    plan: ["Add ginger tea and sweet potato latte to the menu.", "Move the prices out of the sentences and into a table.", "Delete the summer menu file you no longer use."],
    old: "summer-menu.html", done: "Added two winter drinks and moved the prices into a table.", head: "2 files changed",
    acts: [["읽기", "index.html"], ["읽기", "summer-menu.html"], ["수정", "index.html"]], stage: "Building", steps: ["Building", "Security check"],
    from: "A latte is five dollars.", to: "Latte $5.00", add: ["Ginger tea $5.50", "Sweet potato latte $6.00"],
    rest: [["Cafe website", "Polish the booking note", "unread"], ["Sales", "Put December sales in a table", "running"], ["Sales", "Compare with last month", "idle"], ["Instagram", "Three posts for the weekend event", "idle"]],
    see: "See what changed", tools: "Connected tools",
    links: [["Notion", "npx -y @notionhq/notion-mcp-server", ["Find pages", "Read a page", "Create a page"], "Pasted setup"], ["Google Drive", "Finds and reads Drive files", [], "Pasted setup"]], key: "Key",
  },
};

export function readmeScenes({ base, view }) {
  const now = Math.floor(Date.now() / 1000);
  const row0 = base.list[0];
  const conv0 = base.conversations[row0.id];
  const mine0 = conv0.messages.find((m) => m.kind === "mine");
  const at = (folder) => `/Users/me/Documents/Calcifer/${folder}`;
  return Object.entries(TEXT).flatMap(([lang, t]) => {
    const live = (status, step) => ({
      status, stage: status === "waiting" ? "확인 기다림" : t.stage, step, steps: step ? 2 : 0, note: "", plan: t.steps, started: now - (step ? 48 : 12),
      activities: step ? t.acts.map(([kind, detail]) => ({ kind, detail })) : [],
    });
    const rows = (status, running) => [
      { ...row0, folder: at(t.folder), folder_name: t.folder, title: t.title, status, live: running, updated: now - 5 },
      ...t.rest.map(([folder, title, s], i) => ({
        ...row0, id: `readme${i}`, folder: at(folder), folder_name: folder, title, status: s, updated: now - 1500 * (i + 1),
        live: s === "running" ? { stage: t.stage, step: 1, steps: 2, started: now - 90 } : null,
      })),
    ];
    const talk = (running, ...rest) => ({
      [row0.id]: {
        ...conv0, folder: at(t.folder), folder_name: t.folder, title: t.title, live: running, can_revert: !running,
        messages: [{ ...mine0, body: t.ask }, ...rest].map((m, i) => ({ ...m, index: i })),
      },
    });
    const plan = view("plan", "변경 계획", t.plan.join("\n"), { html: `<ol>${t.plan.map((p) => `<li>${p}</li>`).join("")}</ol>`, deletes: [t.old] });
    const page = { path: `${at(t.folder)}/index.html`, name: "index.html", image: false, page: true, read: false, unreadable: false };
    const result = [plan, view("answer", "답변", "", { html: `<p>${t.done}</p>` }), view("summary", "변경 요약", "", { head: t.head, changes: [{ tag: "mod", path: "index.html" }, { tag: "del", path: t.old }], files: [page] })];
    const prefs = { theme: "light", tabs: [row0.id], ...(lang === "en" ? { lang } : {}) };
    const line = (op, text, n) => ({ op, old: op === "del" ? n : null, new: op === "add" ? n : null, text });
    const mocks = {
      revert_preview: { added: [], modified: ["index.html"], removed: [t.old] },
      change_diff: { $by: "path", map: {
        "index.html": { kind: "text", cut: false, same: false, office: false, hunks: [[
          line("del", `  <p>${t.from}</p>`, 12), line("add", `  <p>${t.to}</p>`, 12), ...t.add.map((a, i) => line("add", `  <p>${a}</p>`, 13 + i)),
        ]] },
        [t.old]: { kind: "text", cut: false, same: false, office: false, hunks: [[line("del", lang === "en" ? "Iced peach tea $5.00" : "복숭아 아이스티 5,000원", 1)]] },
      } },
    };
    const wait = live("waiting", 0);
    const work = live("running", 1);
    return [
      { name: `README-1계획-${lang}`, prefs, list: rows("waiting", wait), conversations: talk(wait, plan) },
      {
        // 데모에서 지우기까지 고르는 순간. 결과 장면에서 파일이 지워지니 고른 줄도 1번이어야 한다
        name: `README-1고름-${lang}`, prefs, list: rows("waiting", wait), conversations: talk(wait, plan),
        act: async (p) => {
          await p.keyboard.press("ArrowUp");
          await p.waitForTimeout(200);
        },
      },
      { name: `README-2진행-${lang}`, prefs, list: rows("running", work), conversations: talk(work, plan) },
      { name: `README-3결과-${lang}`, prefs, list: rows("idle", null), conversations: talk(null, ...result) },
      {
        name: `README-4바뀐내용-${lang}`, prefs, list: rows("idle", null), conversations: talk(null, ...result), mocks,
        act: async (p) => {
          await p.getByRole("button", { name: t.see }).first().click();
          await p.waitForTimeout(250);
        },
      },
      {
        name: `README-연결-${lang}`, prefs: { ...prefs, tabs: ["settings"] },
        mocks: { links_get: t.links.map(([kind, summary, tools, source], i) => ({
          name: kind, kind, summary, enabled: true, source, transport: i ? "http" : "stdio",
          tools: tools.map((description, n) => ({ name: ["search", "fetch", "create-pages"][n], description, read_only: n < 2 })),
          read_tools: tools.length ? ["search", "fetch"] : [], values: tools.length ? ["ntn_••••"] : [], unusual: false, needs_ok: false, program: i ? "" : "npx",
          missing: tools.length ? [] : [{ place: "header", key: "Authorization", label: t.key, path: false }],
        })) },
        act: async (p) => {
          await p.getByRole("button", { name: t.tools, exact: true }).click();
          await p.waitForTimeout(300);
        },
      },
    ];
  });
}
