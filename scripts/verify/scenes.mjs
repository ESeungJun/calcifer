// 화면 밖 캡처(pnpm shots)의 장면 목록(#125).
// 대화 자료는 scenes/base.json(진짜 엔진이 만든 list·conversation 답, examples/scene_dump.rs)을 쓰고,
// 장면마다 필요한 상태만 덧씌운다. 나머지 명령의 답은 defaults 에 엔진과 같은 모양으로 둔다.
import { readFileSync } from "node:fs";
import { readmeScenes } from "./scenes/readme.mjs";
import { crossCheckScenes } from "./scenes/cross-check.mjs";
import { handoffScenes } from "./scenes/handoff.mjs";

// 설정 아래에 보이는 버전. 릴리스마다 고치지 않게 package.json 에서 읽는다
const APP_VERSION = JSON.parse(readFileSync(new URL("../../package.json", import.meta.url), "utf8")).version;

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

const GEMINI_SERVICES = [
  { id: "Claude Code", name: "Claude Code", login: "claude auth login", guide: "https://docs.claude.com/claude-code" },
  { id: "Codex", name: "Codex", login: "codex login", guide: "https://developers.openai.com/codex" },
  { id: "Gemini CLI", name: "Gemini CLI", login: "gemini", guide: "https://github.com/google-gemini/gemini-cli" },
];

// 계정 여러 개 장면(이슈 252): 회사 계정은 로그인됨, 개인 계정(Codex)은 로그인 전
const ACCOUNTS = [
  { id: "aaaaaaaaaaaa", service: "Claude Code", name: "회사" },
  { id: "bbbbbbbbbbbb", service: "Codex", name: "개인" },
];
const ACCOUNT_LIMITS = () => {
  const at = Math.floor(Date.now() / 1000) - 300;
  return [
    { service: "claude", at, windows: [{ name: "5시간", used: 18, resets_at: in2h() }, { name: "주간", used: 35, resets_at: in2h() + 86400 * 3 }] },
    { service: `claude@${ACCOUNTS[0].id}`, at, windows: [{ name: "5시간", used: 72, resets_at: in2h() }, { name: "주간", used: 51, resets_at: in2h() + 86400 * 2 }] },
  ];
};

export const defaults = {
  app_info: { version: APP_VERSION, data_dir: "/Users/me/Library/Application Support/Calcifer" },
  services: [
    { id: "Claude Code", name: "Claude Code", login: "claude auth login", guide: "https://docs.claude.com/claude-code" },
    { id: "Codex", name: "Codex", login: "codex login", guide: "https://developers.openai.com/codex" },
  ],
  readiness: "ready",
  // 로그인한 사람(이슈 324): 이름을 알려 주는 서비스만. 메일은 지어낸 값
  whoami: { $by: "service", map: { "Claude Code": { name: "cafe@example.com", plan: "max" } }, else: null },
  keys_retired: false,
  // 스킬 가게 목록(설정 > 스킬): 없으면 null 이 와서 화면이 깨졌다(이슈 431 에서 찾음)
  shop_list: [],
  models: [{ label: "기본 모델", value: null }],
  efforts: ["자동", "보통", "깊게"],
  usage_get: { today: 0, week: 0, week_cost: 0, limits: [] },
  usage_refresh: [],
  accounts_get: [],
  update_check: null,
  update_can_install: false,
  tree: [],
  git_summary: { state: "no_git", branch: null, upstream: null, ahead: 0, behind: 0, changed: [], commits: [], web: null },
  git_prs: { state: "no_remote", items: [], detail: null },
  memory_get: { on: true, items: [], notice: "" },
  // 폴더 지침 창(이슈 137): 지침을 적어 둔 폴더
  folder_guide_get: {
    folder: "/Users/me/카페", folder_name: "메뉴 폴더", preview: "",
    guide: {
      guide: "동네 카페 홍보 자료를 만드는 폴더예요. 손님에게 보내는 글은 존댓말로 써 주세요.",
      keep: ["가격은 원 단위로", "이모지는 쓰지 않기"],
      refs: ["자료/가격표.md", "자료/브랜드 안내서 2026 최종본.pdf"],
      own_memory: false,
      readonly: false,
    },
    missing: ["자료/브랜드 안내서 2026 최종본.pdf"],
  },
  folder_guide_preview:
    "<이 폴더 지침>\n사용자가 이 폴더에 정해 둔 지침이에요. 지금 요청과 부딪히면 지금 요청을 따르세요.\n동네 카페 홍보 자료를 만드는 폴더예요. 손님에게 보내는 글은 존댓말로 써 주세요.\n항상 지킬 것:\n- 가격은 원 단위로\n- 이모지는 쓰지 않기\n늘 참고할 파일(일과 관련 있으면 먼저 읽으세요): 자료/가격표.md\n</이 폴더 지침>",
  share_list: { files: [], cut: false, partial: false },
  folders_get: [],
  policy_get: null,
  lan_get: null,
  remote_get: { on: false, url: null, pair: null, phones: [] },
  route_list: {},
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
        // 셋째 줄: 창이 뒤에 있을 때 끝났고(굵게) 고를 것이 있다(이슈 303)
        : i === 2
          ? { ...r, status: "unread", pick: true, updated: now - 120, live: null }
          : { ...r, status: "idle", updated: now - 3 * 3600, live: null },
  );
}

// 변경 계획 확인(이슈 140): 지울 파일 목록과 번호 선택지
const waitingLive = { status: "waiting", stage: "확인 기다림", step: 0, steps: 0, activities: [], note: "", plan: ["설계", "구현", "보안 검토"], started: Math.floor(Date.now() / 1000) - 40 };
function planThread() {
  const t = thread(view("plan", "변경 계획", "옛 메뉴판 파일을 지우고, 새 메뉴판 menu.html 을 만들게요.", {
    html: "<p>옛 메뉴판 파일을 지우고, 새 메뉴판 menu.html 을 만들게요.</p>",
    deletes: ["옛 메뉴판.txt", "사진/옛 표지 2025 최종.png"],
  }));
  t[ids[0]].live = waitingLive;
  return t;
}

// 연결한 도구로 바깥에 하는 일이 든 계획(이슈 452). `both` 면 지울 파일·명령까지 함께
function toolThread(both, many) {
  if (many) {
    // 파일은 바꾸지 않고 메시지만 여러 곳에 보내는 계획
    const t = thread(view("plan", "변경 계획", "바뀐 가격을 채널마다 알릴게요.", {
      html: "<p>바뀐 가격을 채널마다 알릴게요. 파일은 바꾸지 않아요.</p>",
      outs: ["가게-공지", "주방", "배달", "본점", "2호점", "3호점", "손님-안내"].map((c) => `Slack 의 '${c}' 채널에 바뀐 가격을 알리는 글 보내기`),
    }));
    t[ids[0]].live = waitingLive;
    return t;
  }
  const t = thread(view("plan", "변경 계획", "주문 안내문을 새 가격으로 고치고, 고친 내용을 팀 채널에 알릴게요.", {
    html: "<p>주문 안내문을 새 가격으로 고치고, 고친 내용을 팀 채널에 알릴게요.</p>",
    outs: ["Slack 의 '가게-공지' 채널에 바뀐 가격을 알리는 글 보내기", "Notion 의 '메뉴 관리' 페이지에 새 가격 적기"],
    ...(both ? { deletes: ["옛 안내문.txt"], runs: [{ cmd: "npm test", why: "안내문 링크가 깨지지 않았는지 확인해요" }] } : {}),
  }));
  t[ids[0]].live = waitingLive;
  return t;
}
// 긴 변경 계획(이슈 377): 제목·번호 목록·코드 조각·표가 든 계획 카드가 읽히는지
function longPlanThread() {
  const html = "<p>이름 정리 계획이에요. 대상 파일 6개가 지금 폴더에 모두 있는 것을 확인했어요.</p>"
    + "<h3>바꿀 것</h3><h4>1. 지울 파일(내용이 같은 사본)</h4><ul><li><code>자료/메뉴판 (1).pdf</code> : 원본과 같은 파일이라 지우기만 해요.</li></ul>"
    + "<h4>2. 새 버전을 원본 이름으로</h4><p>이름이 겹치지 않게 아래 순서를 지켜요.</p>"
    + "<ol><li>옛 버전을 <code>_이전</code> 이름으로 복사해요.</li><li><code>(2)</code> 파일을 원본 이름 자리에 덮어써요.</li><li><code>(2)</code> 파일을 지워요.</li></ol>"
    + "<table><thead><tr><th>지금 이름</th><th>바꾼 뒤 이름</th></tr></thead><tbody>"
    + "<tr><td><code>자료/가격표.html</code> (옛 버전)</td><td><code>자료/가격표_이전.html</code></td></tr>"
    + "<tr><td><code>자료/가격표 (2).html</code></td><td><code>자료/가격표.html</code></td></tr>"
    + "<tr><td><code>자료/가게 소개.pdf</code> (옛 버전)</td><td><code>자료/가게 소개_이전.pdf</code></td></tr>"
    + "<tr><td><code>자료/가게 소개 (2).pdf</code></td><td><code>자료/가게 소개.pdf</code></td></tr></tbody></table>";
  const t = thread(view("plan", "변경 계획", "이름 정리 계획이에요.", { html }));
  t[ids[0]].live = waitingLive;
  return t;
}

// 명령 실행 허용(이슈 150): AI 가 돌릴 명령을 쉬운 설명과 함께 보이는 번호 선택지
function runThread() {
  const t = thread(view("plan", "변경 계획", "가게 소개 페이지를 만들고, 다 만든 뒤 링크가 깨지지 않았는지 확인할게요.", {
    html: "<p>메뉴 자료를 정리하고, 다 만든 뒤 형식과 가격 계산이 맞는지 확인할게요.</p>",
    runs_dropped: 1,
    runs: [
      { cmd: "python3 -m json.tool menu.json", why: "메뉴 자료 파일의 형식이 맞는지 확인해요" },
      { cmd: "node --test", why: "가격 계산이 맞게 되는지 시험해요" },
    ],
  }));
  t[ids[0]].live = waitingLive;
  return t;
}

// 첨부 읽음 표시(이슈 139): 첨부 셋 중 둘만 AI 가 열어 본 대화
const A = "/Users/me/Library/Application Support/Calcifer/attachments/a1/";
function readThread() {
  const file = (name, read, unreadable = false) => ({ path: A + name, name, image: name.endsWith(".png"), page: false, read, unreadable });
  const mine = { ...mine0, body: "이 자료로 다음 주 메뉴 안내문을 만들어 줘", index: 0,
    files: [file("메뉴판 2026.docx", true), file("가격표.xlsx", true), file("매장 사진.png", false), file("작년 안내문.hwp", false, true)] };
  const log = view("log", "작업 내역", "", { log: { stage: "요청 확인", seconds: 4, tokens: 1200, cost: 0, denied: [], failed: false,
    items: [{ kind: "읽기", detail: A + "메뉴판 2026.docx.글.txt" }, { kind: "읽기", detail: A + "가격표.xlsx.글.txt" }],
    read: [A + "메뉴판 2026.docx", A + "가격표.xlsx"] } });
  const answer = view("answer", "답변", "", { html: "<p>메뉴판과 가격표를 읽었어요. 다음 주 안내문 초안이에요.</p>" });
  const msgs = [mine, log, answer].map((m, i) => ({ ...m, index: i }));
  // 보내기 전 칩: 한글 파일에 'AI 가 못 읽어요'
  return { [ids[0]]: { ...conv0, messages: msgs, live: null, can_revert: false, attaching: ["/Users/me/Downloads/행사 기획.hwp", "/Users/me/Downloads/사진.png"] } };
}

// 저장 기록 쓰기(이슈 153): 기록 시작 전, 남길 변경과 시도 브랜치가 있는 폴더
const now = Math.floor(Date.now() / 1000);
const gitCommit = (hash, subject, ago) => ({ hash: hash.repeat(40).slice(0, 40), short: hash.repeat(7).slice(0, 7), subject, author: "나", at: now - ago, files: 2, insertions: 5, deletions: 1, merge: false, pushed: false });
const gitBase = {
  state: "ok", branch: "main", upstream: null, ahead: 0, behind: 0, web: null,
  changed: [{ kind: "modified", path: "메뉴판.html" }, { kind: "untracked", path: "가격표.xlsx" }],
  commits: [gitCommit("c", "가격 고침", 600), gitCommit("b", "메뉴 사진 추가", 7200), gitCommit("a", "기록 시작", 86400)],
  branches: [{ name: "main", current: true, only: 0 }, { name: "새-메뉴판", current: false, only: 2 }],
  remote: "origin", upstream: "origin/main", ahead: 2, behind: 1,
};
// 오른쪽 칸 열기. 좁은 창은 패널이 접혀 있어 먼저 열고, 변경·파일·할 일이 아닌 칸은 네 번째 자리의 메뉴에서 고른다(이슈 483)
const TAB_NAMES = { history: "저장 기록|History", reviews: "검토 요청|Reviews", run: "실행|Run", status: "대화 상태|Chat status", phone: "폰 화면|Phone" };
const openTab = async (page, id) => {
  await page.waitForTimeout(150);
  const tab = page.locator(`#rp-tab-${id}`);
  const opener = page.getByRole("button", { name: /^(오른쪽 패널 열기|Open right panel)$/ });
  if (await opener.isVisible()) {
    await opener.click();
    await page.waitForTimeout(150);
  }
  if (await tab.isVisible()) return TAB_NAMES[id] ? undefined : tab.click();
  await page.locator(".rp .nav [aria-haspopup]").click();
  await page.locator(".rp .menu [role=menuitem]", { has: page.locator("b", { hasText: new RegExp(`^(${TAB_NAMES[id]})$`) }) }).click();
};
const openHistory = async (page) => {
  await openTab(page, "history");
  await page.waitForTimeout(150);
};

// 만든 웹페이지 미리보기(이슈 141): 변경 요약에 index.html, 폴더에 개발 서버 스크립트가 있는 package.json
function pageThread() {
  const F = "/Users/me/카페/";
  const page = (name) => ({ path: F + name, name, image: false, page: true, read: false, unreadable: false });
  return thread(
    view("answer", "답변", "", { html: "<p>가게 소개 페이지를 만들었어요. 미리보기로 열어 보고 수정할 곳을 눌러 알려 주세요.</p>" }),
    view("summary", "변경 요약", "", { head: "2개를 만들었어요.", changes: [{ tag: "new", path: "index.html" }, { tag: "new", path: "style.css" }], files: [page("index.html")] }),
  );
}
const pageMocks = {
  tree: [
    { name: "index.html", rel: "index.html", dir: false, depth: 0 },
    { name: "package.json", rel: "package.json", dir: false, depth: 0 },
    { name: "style.css", rel: "style.css", dir: false, depth: 0 },
  ],
};

// 파일 목록 아이콘(이슈 185): 여러 종류가 섞인 폴더
const kindTree = (() => {
  const f = (rel, depth, dir = false) => ({ name: rel.split("/").pop(), rel, dir, depth });
  return [
    f("assets", 0, true), f("assets/logo.svg", 1), f("assets/매장 사진.png", 1), f("assets/앱아이콘.icns", 1),
    f("자료", 0, true), f("자료/가격표.xlsx", 1), f("자료/메뉴판 2026.docx", 1), f("자료/작년 안내문.hwp", 1),
    f("자료/소개 발표.pptx", 1), f("자료/계약서.pdf", 1), f("자료/홍보 영상.mp4", 1), f("자료/배경음.mp3", 1), f("자료/예전 자료.zip", 1),
    f("src", 0, true), f("src/main.rs", 1), f("src/도구.py", 1), f("src/app.ts", 1),
    f("index.html", 0), f("style.css", 0), f("package.json", 0), f("README.md", 0), f("메모.txt", 0), f("LICENSE", 0),
  ];
})();


// 2.0 뒤 기능 묶음 QA(2026-12-16): 대기열·확인 상자·와이파이·휴대폰 확인·웹 조작·폰 화면·함께 쓰는 폴더
const now0 = () => Math.floor(Date.now() / 1000);
// 휴대폰에서 보기(이슈 399). QR 칸은 자리만 채운 그림이라 카메라로 읽히지 않는다(진짜는 엔진이 만듦)
const REMOTE_URL = "http://192.168.0.12:52411/";
const fakeQr = (n) => {
  const eye = (x, y, a, b) => { const i = x - a, j = y - b; return i >= 0 && j >= 0 && i < 7 && j < 7 && (i % 6 === 0 || j % 6 === 0 || (i > 1 && i < 5 && j > 1 && j < 5)); };
  const near = (x, y) => (x < 8 && y < 8) || (x >= n - 8 && y < 8) || (x < 8 && y >= n - 8);
  let d = "";
  for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) if (eye(x, y, 0, 0) || eye(x, y, n - 7, 0) || eye(x, y, 0, n - 7) || (!near(x, y) && (x * 7 + y * 13 + x * y) % 5 < 2)) d += `M${x} ${y}h1v1h-1z`;
  return d;
};
const REMOTE_PAIR = { on: true, url: REMOTE_URL, pair: { url: `${REMOTE_URL}#demo`, left: 580, size: 33, path: fakeQr(33) }, phones: [] };
const REMOTE_ON = { on: true, url: REMOTE_URL, pair: null, phones: [
  { id: "p1", name: "iPhone", added: now0() - 86400, seen: now0() - 200, moved: false },
  { id: "p2", name: "안드로이드 휴대폰", added: now0() - 864000, seen: now0() - 500000, moved: true },
] };
/** 만들기 단계를 하는 중(이슈 483): 네 단계 중 지금 자리와 방금 한 일 */
const working = () => {
  const t = thread(view("answer", "답변", "", { html: "<p>메뉴 자료를 정리하고, 다 만든 뒤 가격 계산이 맞는지 확인할게요.</p>" }));
  t[ids[0]].live = { status: "running", stage: "구현", step: 2, steps: 4, note: "", plan: ["설계", "구현", "유지보수", "보안 검토"], started: now0() - 72, activities: [{ kind: "읽기", detail: "메뉴.md" }, { kind: "읽기", detail: "사진/라떼.png" }, { kind: "읽기", detail: "사진/모카.png" }, { kind: "수정", detail: "style.css" }, { kind: "명령", detail: "node --test" }, { kind: "수정", detail: "index.html" }] };
  return t;
};
const runningLive = (activities = []) => ({ status: "running", stage: "구현", step: 2, steps: 3, activities, note: "", plan: ["설계", "구현", "보안 검토"], started: now0() - 75 });
function queueThread() {
  const t = thread(view("answer", "답변", "소개 글을 다듬는 중이에요.", { html: "<p>소개 글을 다듬는 중이에요.</p>" }));
  t[ids[0]].live = runningLive();
  t[ids[0]].queued = { items: [
    { text: "가격표도 넣어 줘. 아메리카노는 4,500원, 라테는 5,000원으로 바꾸고 표 아래에 원산지도 적어 줘", files: 0 },
    { text: "사진 정리해 줘", files: 2 },
  ], held: false };
  return t;
}
function choiceThread() {
  return thread(view("answer", "답변", "어떤 말투가 좋을까요?", { html: "<p>어떤 말투가 좋을까요? 손님이 처음 읽는 글이라 첫 문장이 중요해요.</p>",
    choices: ["따뜻하고 다정한 말투", "짧고 단정한 말투", "유쾌하고 가벼운 말투"] }));
}
// 도구 연결 도우미 대화(이슈 348): AI 가 한 단계씩 알려 주고, 토큰은 입력창 위 연결 칸에 넣는다
function helperThread() {
  const t = thread(view("answer", "답변", "먼저 토큰 페이지를 열어요.", { html: "<p>GitHub 연결을 같이 해 볼게요. 먼저 아래 연결 칸의 <b>GitHub 토큰 페이지 열기</b> 버튼을 눌러 주세요. 페이지가 열리면 알려 주세요.</p>" }));
  t[ids[0]] = { ...t[ids[0]], title: "GitHub 연결 도우미", helper: "github" };
  return t;
}
// 컴퓨터 앱 대신 조작 중(이슈 256)
function desktopThread() {
  const t = thread(view("answer", "답변", "메모 앱에 장보기 목록을 적을게요.", { html: "<p>메모 앱에 장보기 목록을 적을게요.</p>" }));
  t[ids[0]].live = runningLive([{ kind: "연결", detail: "desktop desktop_look", done: true }, { kind: "연결", detail: "desktop desktop_press" }]);
  return t;
}
function browsingThread() {
  const t = thread(view("answer", "답변", "예약 페이지를 열어 볼게요.", { html: "<p>예약 페이지를 열어 볼게요.</p>" }));
  t[ids[0]].live = runningLive([{ kind: "연결", detail: "browser browser_navigate", done: true }, { kind: "연결", detail: "browser browser_snapshot" }]);
  return t;
}
const lanMocks = {
  lan_preview: { shown: 6, sample: ["index.html", "style.css", "메뉴.md", "사진/가게 앞.png", "사진/라테.png", "가격표.csv"], secret: [".env", "결제 키 메모.txt"], app: true },
  lan_get: null,
  lan_start: { url: "http://192.168.0.12:52344/s/6f1c2a9d4b7e4c1fa0d3e8b5c2a1f907/" },
};
const openLan = async (page) => {
  await page.getByRole("button", { name: /메뉴$/ }).first().click();
  await page.getByRole("menuitem", { name: "공유…" }).click(); // 이슈 403
  await page.getByRole("menuitem", { name: "같은 와이파이로 보여 주기" }).click();
  await page.waitForTimeout(400);
};
const cloudReady = {
  problems: [],
  record: false,
  login: false,
  branch: "main",
  web: "https://github.com/someone/cafe",
  list: [{ id: "session_01Ab3xY9", url: "https://claude.ai/code/session_01Ab3xY9", at: Date.now() - 40 * 60 * 1000, task: "메뉴판에 계절 음료 가격을 넣고 휴대폰에서도 보기 좋게 바꿔 줘", branch: "main" }],
};
const cloudMocks = (st) => ({
  cloud_state: st,
  cloud_branches: [
    { name: "claude/menu-season-price-k3d9", at: Math.floor(Date.now() / 1000) - 600, subject: "계절 음료 가격과 휴대폰 화면 맞춤", current: false },
    { name: "claude/fix-photo-size", at: Math.floor(Date.now() / 1000) - 86400 * 2, subject: "사진 크기 줄이기", current: true },
  ],
});
const openCloud = async (page) => {
  await page.getByRole("button", { name: /메뉴$/ }).first().click();
  await page.getByRole("menuitem", { name: "공유…" }).click(); // 이슈 403
  await page.getByRole("menuitem", { name: "클라우드로 넘기기" }).click();
  await page.waitForTimeout(400);
};
const teamView = (joined) => ({
  folder: "2026 메뉴와 가격표",
  on: joined,
  joined,
  name: joined ? "민지" : "",
  busy: joined ? "준호" : null,
  others: joined
    ? [
        {
          id: "bbbbbbbbbbbb", name: "준호", updated: Math.floor(Date.now() / 1000) - 180,
          sessions: [
            { id: "t1", title: "이번 주 메뉴 안내문 만들기", updated: 1, messages: [
              { kind: "mine", title: "", body: "메뉴판과 가격표로 다음 주 안내문 초안을 만들어 줘" },
              { kind: "answer", title: "", body: "메뉴판과 가격표를 읽었어요. 계절 음료 3종을 맨 위에 두고, 가격은 원 단위로 맞춘 초안이에요." },
            ] },
            { id: "t2", title: "가격표 맞춤법 확인", updated: 1, messages: [] },
          ],
        },
        { id: "cccccccccccc", name: "서연", updated: Math.floor(Date.now() / 1000) - 86400 * 2, sessions: [] },
      ]
    : [],
});
const PIXEL = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mN8+P9/PQAJYwN1Yd8gRQAAAABJRU5ErkJggg==";

/** 폴더 묶음 장면들이 함께 쓰는 대화 목록(이슈 363·372·383) */
function folderRows() {
  const [a, b, c, d] = rowStates([...base.list, base.list[0]]);
  const at = (r, id, folder, title, extra = {}) => ({ ...r, id, title, folder, folder_name: folder.split("/").pop(), ...extra });
  const shop = "/Users/me/Desktop/가게";
  const web = "/Users/me/Projects/웹";
  const ago = (m) => now0() - m * 60;
  return [
    at(a, ids[0], `${shop}/홈페이지`, "첫 화면 사진 바꾸기", { repo: true, updated: ago(3) }),
    // 하위 폴더 안의 딸린 대화(가장 깊은 들여쓰기, 리뷰 지적)
    at(d, "f-kid", `/Users/me/Library/Calcifer/spaces/w1/홈페이지`, "첫 화면 사진 바꾸기 (안 1)",
      { status: "unread", parent: ids[0], origin: `${shop}/홈페이지`, origin_name: "홈페이지", label: "안 1", updated: ago(4) }),
    // 고른 모델은 한 줄 끝에 보인다(이슈 372). 기본 모델이면 서비스 아이콘만
    at(d, "f-shop", shop, "올해 행사 계획", { updated: ago(180), meta: "Claude Code, Opus 5.5, 균형" }),
    // 아직 보내지 않은 새 대화: 서비스 아이콘이 없으면 그 자리도 없다(이슈 303)
    at(d, "f-new", `${shop}/메뉴판`, "새 대화", { meta: "", preview: "", updated: 0 }),
    at(b, "f-menu", `${shop}/메뉴판`, "겨울 메뉴 가격 정리", { updated: ago(25) }),
    at(d, "f-menu2", `${shop}/메뉴판`, "봄 메뉴 사진 고르기", { updated: ago(600) }),
    at(c, "f-blog", `${web}/블로그`, "글 목록 화면 고치기", { repo: true }),
    at(d, "f-mall", `${web}/쇼핑몰`, "주문 확인 메일 문구", { repo: true, updated: ago(300), meta: "Codex, GPT-5.5, 자동" }),
    at(d, "f-calc", "/Users/me/Documents/Calcifer/메뉴 폴더", "가격표 정리"),
    at(d, "f-calc2", "/Users/me/Documents/Calcifer/빈 폴더", "카페 소개 페이지"),
  ];
}

// 대화 줄 ⋯ › 공유… 안의 항목, 입력창 ＋ 메뉴의 항목으로 창을 연다(이슈 427)
const shareMenu = (item) => async (page) => {
  await page.getByRole("button", { name: /메뉴$/ }).first().click();
  await page.getByRole("menuitem", { name: "공유…" }).click(); // 이슈 403
  await page.getByRole("menuitem", { name: item }).click();
};
const plusMenu = (item) => async (page) => {
  await page.locator(".plus > button").first().click();
  await page.getByRole("menuitem", { name: item }).click();
};

export const scenes = [
  ...["light", "dark"].map((theme) => ({
    name: theme === "light" ? "클라우드-준비" : "클라우드-준비-다크",
    prefs: { theme, tabs: [ids[0]] },
    mocks: cloudMocks({
      problems: [
        "기록에 안 남긴 변경이 3개 있고, GitHub 에 아직 올리지 않은 것도 있어요. 변경을 기록으로 남긴 뒤 '올리기'를 눌러 주세요.",
      ],
      record: true,
      login: false,
      branch: "main",
      web: "https://github.com/someone/cafe",
      list: [],
    }),
    act: openCloud,
  })),
  ...["light", "dark"].map((theme) => ({
    name: theme === "light" ? "클라우드-가져오기" : "클라우드-가져오기-다크",
    prefs: { theme, tabs: [ids[0]] },
    mocks: cloudMocks(cloudReady),
    act: async (page) => {
      await openCloud(page);
      await page.getByLabel("클라우드에서 할 일").fill("사진 아래에 짧은 설명을 붙여 줘");
      await page.getByRole("button", { name: "가져오기" }).click();
      await page.waitForTimeout(400);
    },
  })),
  ...["light", "dark"].map((theme) => ({
    name: theme === "light" ? "대기열-수정" : "대기열-수정-다크",
    prefs: { theme, tabs: [ids[0]] },
    list: base.list.map((r, i) => (i === 0 ? { ...r, status: "running", live: { stage: "구현", step: 2, steps: 3, started: now0() - 75 } } : r)),
    conversations: queueThread(),
  })),
  ...["light", "dark"].map((theme) => ({
    name: theme === "light" ? "보기-번호" : "보기-번호-다크",
    prefs: { theme, tabs: [ids[0]] },
    conversations: choiceThread(),
  })),
  // 강조는 하나만(이슈 323): 첫 보기에 포커스가 있는 채 둘째 보기에 마우스를 올린다
  {
    name: "보기-올림",
    prefs: { theme: "light", tabs: [ids[0]] },
    conversations: choiceThread(),
    // 고를 것이 있는 대화는 목록·탭에도 표시가 뜬다(이슈 303)
    list: base.list.map((r, i) => (i === 0 ? { ...r, status: "idle", pick: true, live: null } : r)),
    act: async (page) => {
      const second = page.getByRole("group", { name: "보기" }).getByRole("button", { name: "짧고 단정한 말투" });
      await second.hover();
      await page.waitForTimeout(300);
      await second.hover({ position: { x: 40, y: 12 } });
      await page.waitForTimeout(200);
    },
  },
  // '직접 쓰기'는 그 칸 안에서 적는다(이슈 323)
  {
    name: "보기-직접쓰기",
    prefs: { theme: "light", tabs: [ids[0]] },
    conversations: choiceThread(),
    act: async (page) => {
      await page.getByRole("group", { name: "보기" }).getByRole("button", { name: "직접 쓰기" }).click();
      await page.keyboard.type("친근한 반말로");
      await page.waitForTimeout(200);
    },
  },
  ...["light", "dark"].map((theme) => ({
    name: theme === "light" ? "와이파이-보여주기" : "와이파이-보여주기-다크",
    prefs: { theme, tabs: [ids[0]] },
    mocks: lanMocks,
    act: openLan,
  })),
  {
    name: "와이파이-켬",
    prefs: { theme: "light", tabs: [ids[0]] },
    mocks: lanMocks,
    act: async (page) => {
      await openLan(page);
      await page.getByRole("button", { name: "링크 켜기" }).click();
      await page.waitForTimeout(400);
    },
  },
  {
    name: "와이파이-링크띠",
    prefs: { theme: "light", tabs: [ids[0]] },
    mocks: lanMocks,
    act: async (page) => {
      await openLan(page);
      await page.getByRole("button", { name: "링크 켜기" }).click();
      await page.waitForTimeout(300);
      await page.getByRole("dialog", { name: "같은 와이파이로 보여 주기" }).getByRole("button", { name: "닫기", exact: true }).click();
      await page.waitForTimeout(300);
    },
  },
  // 설정 › 모바일 연동 '휴대폰에서 보기'(이슈 156·399): 꺼짐, QR 로 묶기, 묶은 휴대폰
  ...[
    ["설정-휴대폰-꺼짐", "light", { on: false, url: null, pair: null, phones: [] }],
    ["설정-휴대폰-묶기", "light", REMOTE_PAIR],
    ["설정-휴대폰-묶기-다크", "dark", REMOTE_PAIR],
    ["설정-휴대폰확인", "light", REMOTE_ON],
    ["설정-휴대폰확인-다크", "dark", REMOTE_ON],
  ].map(([name, theme, view]) => ({
    name,
    prefs: { theme, tabs: ["settings"] },
    mocks: { remote_get: view, messenger_get: { connected: true, bot: "calci_shop_bot", folder: "/Users/me/Documents/가게 운영", paired: true, code: null, code_left: 0, alert: true, problem: null } },
    act: async (page) => {
      await page.getByRole("button", { name: "모바일 연동" }).evaluate((b) => b.click());
      await page.waitForTimeout(300);
    },
  })),
  // 함께 쓰는 작업 공간(이슈 248): 대화 ⋯ 메뉴, 켜기 전, 함께 쓰는 중(바꾸는 사람 알림·상대 대화 펼침)
  {
    name: "대화메뉴",
    prefs: { theme: "light", tabs: [ids[0]] },
    act: async (page) => {
      await page.getByRole("button", { name: /메뉴$/ }).first().click();
      await page.waitForTimeout(300);
    },
  },
  ...[
    ["함께쓰기-켜기전", "light", teamView(false)],
    ["함께쓰기-함께", "light", teamView(true)],
    ["함께쓰기-함께-다크", "dark", teamView(true)],
  ].map(([name, theme, view]) => ({
    name,
    prefs: { theme, tabs: [ids[0]] },
    mocks: { team_get: view },
    act: async (page) => {
      await page.getByRole("button", { name: /메뉴$/ }).first().click();
      await page.getByRole("menuitem", { name: "공유…" }).click(); // 이슈 403
      await page.getByRole("menuitem", { name: "함께 쓰기" }).click();
      await page.waitForTimeout(400);
      if (view.joined) {
        await page.getByText("이번 주 메뉴 안내문 만들기").click();
        await page.waitForTimeout(300);
      }
    },
  })),
  // 메신저로 일 맡기기(이슈 247): 연결 전·묶기 코드·묶인 뒤
  ...[
    ["설정-메신저-연결전", "light", null],
    ["설정-메신저-묶기", "light", { connected: true, bot: "calci_shop_bot", folder: null, paired: false, code: "K7PQ2M9X", code_left: 540, problem: null }],
    ["설정-메신저-묶임", "light", { connected: true, bot: "calci_shop_bot", folder: "/Users/me/Documents/가게 운영/2026 메뉴와 가격표", paired: true, code: null, code_left: 0, problem: null }],
    ["설정-메신저-묶임-다크", "dark", { connected: true, bot: "calci_shop_bot", folder: "/Users/me/Documents/가게 운영/2026 메뉴와 가격표", paired: true, code: null, code_left: 0, problem: null }],
  ].map(([name, theme, view]) => ({
    name,
    prefs: { theme, tabs: ["settings"] },
    mocks: { remote_get: { on: false, url: null, pair: null, phones: [] }, messenger_get: view ?? { connected: false, bot: "", folder: null, paired: false, code: null, code_left: 0, problem: null } },
    act: async (page) => {
      await page.getByRole("button", { name: "모바일 연동" }).click();
      await page.waitForTimeout(150);
      await page.evaluate(() => document.querySelector("#messenger")?.scrollIntoView({ block: "end" }));
      await page.waitForTimeout(300);
    },
  })),
  ...["light", "dark"].map((theme) => ({
    name: theme === "light" ? "브라우저-조작-띠" : "브라우저-조작-띠-다크",
    prefs: { theme, tabs: [ids[0]] },
    list: base.list.map((r, i) => (i === 0 ? { ...r, status: "running", live: { stage: "구현", step: 2, steps: 3, started: now0() - 75 } } : r)),
    conversations: browsingThread(),
  })),
  ...["light", "dark"].map((theme) => ({
    name: theme === "light" ? "앱-조작-띠" : "앱-조작-띠-다크",
    prefs: { theme, tabs: [ids[0]] },
    list: base.list.map((r, i) => (i === 0 ? { ...r, status: "running", live: { stage: "구현", step: 2, steps: 3, started: now0() - 75 } } : r)),
    conversations: desktopThread(),
  })),
  ...["light", "dark"].map((theme) => ({
    name: theme === "light" ? "설정-앱조작" : "설정-앱조작-다크",
    prefs: { theme, tabs: ["settings"], browse_sites: ["https://booking.example.com"], desktop_apps: [{ name: "메모", bundle: "com.apple.Notes" }, { name: "캘린더", bundle: "com.apple.iCal" }, { name: "Mail", bundle: "com.apple.mail", read_ask: true }] },
    // 고르기 목록(이슈 296): 막는 앱은 엔진이 뺀 뒤의 목록
    mocks: { desktop_supported: true, desktop_installed: [{ name: "메모", bundle: "com.apple.Notes" }, { name: "캘린더", bundle: "com.apple.iCal" }, { name: "미리 알림", bundle: "com.apple.reminders" }, { name: "카카오톡", bundle: "com.kakao.KakaoTalkMac" }, { name: "Slack", bundle: "com.tinyspeck.slackmacgap" }] },
    act: async (page) => {
      // 설정 › 웹·앱 쓰기(이슈 402)
      await page.getByRole("button", { name: "웹·앱 쓰기" }).click();
      await page.waitForTimeout(200);
      await page.evaluate(() => (document.querySelector("#desktop") ?? document.querySelector("#browse"))?.scrollIntoView({ block: "start" }));
      const pick = page.getByRole("button", { name: "설치된 앱에서 고르기" });
      if (await pick.count()) await pick.click();
      await page.waitForTimeout(300);
    },
  })),
  ...["light", "dark"].map((theme) => ({
    name: theme === "light" ? "폰-화면" : "폰-화면-다크",
    prefs: { theme, tabs: [ids[0]] },
    mocks: { phone_list: [{ kind: "android", id: "emulator-5554", name: "Pixel 8 (에뮬레이터)" }, { kind: "ios", id: "A1B2C3D4-0000-1111-2222-333344445555", name: "iPhone 16 Pro" }], phone_shot: PIXEL },
    act: async (page) => {
      await openTab(page, "phone");
      await page.waitForTimeout(600);
    },
  })),
  ...["light", "dark"].map((theme) => ({
    name: theme === "light" ? "함께쓰는폴더" : "함께쓰는폴더-다크",
    prefs: { theme, tabs: [ids[0]] },
    mocks: { folders_get: [{ path: "/Users/me/Documents/가게 사진", name: "가게 사진" }, { path: "/Users/me/Documents/블로그 원고 2026", name: "블로그 원고 2026" }] },
  })),
  // 올리기·받기와 검토 요청(이슈 154): 시도 브랜치에 열린 요청 하나(검사 실패), 만들 수 있는 상태
  ...["light", "dark"].map((theme) => ({
    name: theme === "light" ? "검토요청-신호등" : "검토요청-신호등-다크",
    prefs: { theme, tabs: [ids[0]] },
    mocks: {
      git_summary: { ...gitBase, branch: "새-메뉴판", upstream: "origin/새-메뉴판", ahead: 0, behind: 0, changed: [], web: "https://github.com/a/b" },
      git_prs: { state: "ok", detail: null, items: [
        { number: 12, title: "메뉴판에 계절 메뉴 추가", state: "OPEN", draft: false, author: "나", updated_at: new Date(Date.now() - 3600e3).toISOString(), url: "https://github.com/a/b/pull/12", head: "새-메뉴판", base: "main", head_oid: "1a2b3c4d" },
        { number: 11, title: "가격표 글자 키우기", state: "OPEN", draft: false, author: "나", updated_at: new Date(Date.now() - 86400e3).toISOString(), url: "https://github.com/a/b/pull/11", head: "글자", base: "main", head_oid: "2b3c4d5e" },
        { number: 9, title: "첫 화면 사진 바꾸기", state: "MERGED", draft: false, author: "나", updated_at: new Date(Date.now() - 3 * 86400e3).toISOString(), url: "https://github.com/a/b/pull/9", head: "사진", base: "main", head_oid: "3c4d5e6f" },
      ] },
      git_pr_checks: { state: "fail", items: [{ name: "검사", bucket: "fail", link: "https://github.com/a/b/actions" }] },
    },
    act: async (page) => {
      await openTab(page, "reviews");
      await page.waitForTimeout(250);
    },
  })),
  // 필요한 칸만 보이는 오른쪽 패널과 '더 보기'(이슈 401): 기록·실행할 것·기기가 없는 폴더
  ...["light", "dark"].map((theme) => ({
    name: theme === "light" ? "패널-더보기" : "패널-더보기-다크",
    prefs: { theme, tabs: [ids[0]] },
    mocks: { git_summary: { ...gitBase, state: "not_repo", branch: null, changed: [], commits: [], branches: [] } },
    act: async (page) => {
      await page.waitForTimeout(200);
      const opener = page.getByRole("button", { name: /^(오른쪽 패널 열기|Open right panel)$/ });
      if (await opener.isVisible()) await opener.click();
      await page.locator(".rp .nav [aria-haspopup]").click();
      await page.waitForTimeout(150);
    },
  })),
  // 터미널로 끝나던 안내를 앱 안에서(이슈 404): GitHub 로그인 전, git 이 없을 때, 웹사이트 조작 준비
  {
    name: "검토요청-로그인필요",
    prefs: { theme: "light", tabs: [ids[0]] },
    mocks: { git_summary: { ...gitBase, web: "https://github.com/me/cafe" }, git_prs: { state: "logged_out", items: [], detail: null } },
    act: async (page) => {
      await openTab(page, "reviews");
      await page.waitForTimeout(300);
    },
  },
  // gh 가 없을 때 앱 안에서 받아 두기(이슈 414)
  {
    name: "검토요청-gh없음",
    prefs: { theme: "light", tabs: [ids[0]] },
    mocks: { git_summary: { ...gitBase, web: "https://github.com/me/cafe" }, git_prs: { state: "no_gh", items: [], detail: null }, gh_installable: true },
    act: async (page) => {
      await openTab(page, "reviews");
      await page.waitForTimeout(300);
    },
  },
  {
    name: "검토요청-로그인코드",
    prefs: { theme: "light", tabs: [ids[0]] },
    mocks: { git_summary: { ...gitBase, web: "https://github.com/me/cafe" }, git_prs: { state: "logged_out", items: [], detail: null }, gh_login_state: { kind: "code", code: "AB12-CD34", url: "https://github.com/login/device" } },
    act: async (page) => {
      await openTab(page, "reviews");
      await page.waitForTimeout(300);
    },
  },
  {
    name: "저장기록-git없음",
    prefs: { theme: "light", tabs: [ids[0]] },
    mocks: { git_summary: { ...gitBase, state: "no_git", branch: null, changed: [], commits: [], branches: [], web: null }, prereq_status: { node: null, node_major: 0, chrome: false, node_installable: true, git_installable: true } },
    act: openHistory,
  },
  {
    name: "설정-웹사이트조작",
    prefs: { theme: "light", tabs: ["settings"] },
    mocks: { prereq_status: { node: null, node_major: 0, chrome: false, node_installable: true, git_installable: true } },
    act: async (page) => {
      await page.getByRole("button", { name: "웹·앱 쓰기" }).click();
      await page.waitForTimeout(200);
      await page.evaluate(() => document.querySelector("#browse")?.scrollIntoView({ block: "center" }));
      await page.waitForTimeout(200);
    },
  },
  // 저장 기록 쓰기(이슈 153)
  {
    name: "저장기록-시작",
    prefs: { theme: "light", tabs: [ids[0]] },
    mocks: { git_summary: { ...gitBase, state: "not_repo", branch: null, changed: [], commits: [], branches: [] } },
    act: openHistory,
  },
  ...["light", "dark"].map((theme) => ({
    name: theme === "light" ? "저장기록-쓰기" : "저장기록-쓰기-다크",
    prefs: { theme, tabs: [ids[0]] },
    mocks: { git_summary: gitBase },
    act: async (page) => {
      await openHistory(page);
      await page.getByRole("button", { name: /메뉴 사진 추가/ }).click();
      await page.waitForTimeout(150);
    },
  })),
  {
    name: "저장기록-돌아가기",
    prefs: { theme: "light", tabs: [ids[0]] },
    mocks: {
      git_summary: { ...gitBase, changed: [] },
      git_commit_files: [{ kind: "added", path: "사진/라테.png" }, { kind: "modified", path: "메뉴판.html" }],
      git_restore_preview: [{ kind: "deleted", path: "사진/라테.png" }, { kind: "modified", path: "메뉴판.html" }, { kind: "modified", path: "가격표.md" }],
    },
    act: async (page) => {
      await openHistory(page);
      await page.getByRole("button", { name: /메뉴 사진 추가/ }).click();
      const back = page.getByRole("button", { name: "이때로 돌아가기" });
      if (await back.count()) await back.click();
      await page.waitForTimeout(200);
    },
  },
  // 웹페이지 미리보기(이슈 141)
  ...["light", "dark"].map((theme) => ({
    name: theme === "light" ? "웹페이지-미리보기" : "웹페이지-미리보기-다크",
    prefs: { theme, tabs: [ids[0]] },
    conversations: pageThread(),
    mocks: pageMocks,
  })),
  // 앞선 변경 시점으로 되돌리기(이슈 210): 세 번 수정한 대화. 앞 두 요약 카드에 '이 변경 전으로 되돌리기'
  ...["light", "dark", "box"].map((theme) => ({
    name: { light: "앞선변경", dark: "앞선변경-다크", box: "앞선변경-확인" }[theme],
    prefs: { theme: theme === "dark" ? "dark" : "light", tabs: [ids[0]] },
    conversations: (() => {
      const sum = (head, path) => view("summary", "변경 요약", "", { head, changes: [{ tag: "mod", path }], files: [] });
      const ask = (body) => ({ ...mine0, body });
      const c = thread(
        view("answer", "답변", "", { html: "<p>소개 글을 짧게 다듬었어요.</p>" }),
        sum("1개를 수정했어요.", "소개.md"),
        ask("가격표도 넣어 줘"),
        view("answer", "답변", "", { html: "<p>가격표를 추가했어요.</p>" }),
        sum("1개를 수정했어요.", "메뉴.md"),
        ask("사진은 가로로 두 장씩 놓아 줘"),
        view("answer", "답변", "", { html: "<p>사진 배치를 바꿨어요.</p>" }),
        sum("1개를 수정했어요.", "index.html"),
      );
      c[ids[0]].can_revert = true;
      c[ids[0]].earlier = [2, 5];
      return c;
    })(),
    mocks: {
      revert_to_preview: { changes: { added: ["가격표.csv"], modified: ["메뉴.md", "index.html"], removed: [] }, undo: 2 },
    },
    act: async (page) => {
      if (theme !== "box") return;
      await page.getByRole("button", { name: "이 변경 전으로 되돌리기" }).nth(1).click();
      await page.getByText(/그 뒤 변경까지/).waitFor();
    },
  })),
  // 바뀐 내용 전후 보기(이슈 206): 마지막 변경 요약 카드, 되돌릴 수 있는 상태
  ...["light", "dark", "card"].map((theme) => ({
    name: { light: "바뀐내용", dark: "바뀐내용-다크", card: "바뀐내용-카드" }[theme],
    prefs: { theme: theme === "dark" ? "dark" : "light", tabs: [ids[0]] },
    conversations: (() => {
      const c = thread(
        view("answer", "답변", "", { html: "<p>메뉴판의 가격을 올리고 새 메뉴를 추가했어요.</p>" }),
        view("summary", "변경 요약", "", { head: "1개를 만들고, 1개를 수정했어요.", changes: [{ tag: "mod", path: "메뉴.md" }, { tag: "new", path: "가격표.csv" }], files: [] }),
      );
      c[ids[0]].can_revert = true;
      return c;
    })(),
    mocks: {
      revert_preview: { added: ["가격표.csv"], modified: ["메뉴.md"], removed: [] },
      change_diff: {
        kind: "text", cut: false, same: false,
        hunks: [[
          { op: "same", old: 1, new: 1, text: "# 메뉴" },
          { op: "same", old: 2, new: 2, text: "" },
          { op: "del", old: 3, new: null, text: "- 아메리카노 3,800원" },
          { op: "del", old: 4, new: null, text: "- 카페라테 4,300원" },
          { op: "add", old: null, new: 3, text: "- 아메리카노 4,000원" },
          { op: "add", old: null, new: 4, text: "- 카페라테 4,500원" },
          { op: "add", old: null, new: 5, text: "- 말차 라테 5,000원 (계절 한정)" },
          { op: "same", old: 5, new: 6, text: "" },
          { op: "same", old: 6, new: 7, text: "영업 시간: 매일 9시~21시" },
        ]],
      },
    },
    act: async (page) => {
      if (theme === "card") return;
      const b = page.getByRole("button", { name: "바뀐 내용 보기", exact: true });
      if (await b.count()) {
        await b.click();
        await page.waitForTimeout(250);
      }
    },
  })),
  // 바뀐 내용이 여러 갈래일 때(이슈 443): 통째로 새로 쓴 문장·모양만 바뀐 파일·지운 파일 / 많이 바뀐 파일 / 줄 단위로 보기
  ...["여러파일", "여러파일-다크", "많음", "줄단위", "영어", "되돌리기창"].map((kind) => ({
    name: `바뀐곳-${kind}`,
    prefs: { theme: kind.endsWith("다크") ? "dark" : "light", tabs: [ids[0]], ...(kind === "영어" ? { lang: "en" } : {}) },
    conversations: (() => {
      const c = thread(
        view("answer", "답변", "", { html: "<p>소개 페이지를 다듬었어요.</p>" }),
        view("summary", "변경 요약", "", { head: "3개를 수정했어요.", changes: [{ tag: "mod", path: "index.html" }], files: [{ path: "index.html", name: "index.html", image: false, page: true, read: false, unreadable: false }] }),
      );
      c[ids[0]].can_revert = true;
      return c;
    })(),
    mocks: {
      revert_preview: kind === "많음" ? { added: [], modified: ["메뉴.md"], removed: [] } : { added: [], modified: ["index.html", "style.css"], removed: ["옛 안내문.txt"] },
      change_diff: { $by: "path", map: {
        "index.html": { kind: "text", cut: false, same: false, office: false, hunks: [[
          { op: "same", old: 11, new: 11, text: "  <h1>동네 카페</h1>" },
          { op: "del", old: 12, new: null, text: "  <p>커피와 디저트를 파는 동네 카페입니다.</p>" },
          { op: "add", old: null, new: 12, text: '  <p class="lead">아침 8시부터 직접 구운 빵과 커피를 내는 곳이에요. 주차는 가게 뒤편에 두 대까지 할 수 있고, 자리가 없으면 건너편 공영 주차장을 이용해 주세요.</p>' },
          { op: "same", old: 13, new: 13, text: "" },
          { op: "del", old: 14, new: null, text: "  <li>아메리카노 <b>3,800원</b></li>" },
          { op: "add", old: null, new: 14, text: "  <li>아메리카노 <b>4,000원</b></li>" },
          { op: "add", old: null, new: 15, text: '  <script src="map.js"></script>' },
        ]] },
        "style.css": { kind: "text", cut: false, same: false, office: false, hunks: [[
          { op: "del", old: 3, new: null, text: "  color: gray;" },
          { op: "add", old: null, new: 3, text: "  color: black;" },
        ]] },
        "옛 안내문.txt": { kind: "text", cut: false, same: false, office: false, hunks: [[
          { op: "del", old: 1, new: null, text: "3월부터 가격이 오릅니다." },
          { op: "del", old: 2, new: null, text: "자세한 내용은 매장에 문의해 주세요." },
        ]] },
        "메뉴.md": { kind: "text", cut: false, same: false, office: false, hunks: [[
          ...Array.from({ length: 14 }, (_, i) => ({ op: "del", old: i + 1, new: null, text: `- 계절 음료 ${i + 1}번 4,${300 + i}원` })),
          ...Array.from({ length: 14 }, (_, i) => ({ op: "add", old: null, new: i + 1, text: `- 계절 음료 ${i + 1}번 4,${500 + i}원` })),
        ]] },
      } },
    },
    act: async (page) => {
      if (kind === "되돌리기창") {
        await page.getByRole("button", { name: "변경 되돌리기" }).first().click();
        await page.getByRole("dialog").getByRole("button", { name: "index.html 바뀐 내용 보기" }).click();
      } else await page.getByRole("button", { name: kind === "영어" ? "See what changed" : "바뀐 내용 보기", exact: true }).first().click();
      if (kind === "줄단위") await page.getByRole("button", { name: "줄 단위로 보기" }).first().click();
      await page.waitForTimeout(250);
    },
  })),
  // 파일 목록 아이콘(이슈 185)
  ...["light", "dark"].map((theme) => ({
    name: theme === "light" ? "파일목록" : "파일목록-다크",
    prefs: { theme, tabs: [ids[0]] },
    mocks: { tree: kindTree },
  })),
  // 패널 안 파일 보기(이슈 204): 파일을 누르면 목록 자리에 글·표가 보인다
  ...[
    ["파일보기-마크다운", "README.md", {
      kind: "text", cut: false, text: "",
      html: "<h1>동네 카페 소개 페이지</h1><p>메뉴와 가격, 영업 시간을 한 장에 담은 페이지예요.</p><h2>파일</h2><ul><li><code>index.html</code>: 첫 화면</li><li><code>style.css</code>: 색과 글자</li></ul>",
    }],
    ["파일보기-표", "메모.txt", {
      kind: "table", cut: false,
      rows: [["메뉴", "가격", "비고"], ["아메리카노", "4,000", ""], ["카페라테", "4,500", "우유 변경 가능"], ["말차 라테", "5,000", "계절 한정"], ["크루아상", "3,500", ""]],
    }],
  ].flatMap(([name, file, peek]) =>
    ["light", "dark"].map((theme) => ({
      name: theme === "light" ? name : `${name}-다크`,
      prefs: { theme, tabs: [ids[0]] },
      mocks: { tree: kindTree, file_peek: peek },
      act: async (page) => {
        await openTab(page, "files");
        await page.getByRole("button", { name: new RegExp(file.replace(".", "\\.")) }).first().click();
        await page.waitForTimeout(200);
      },
    })),
  ),
  ...["light", "dark"].map((theme) => ({
    name: theme === "light" ? "계획-명령" : "계획-명령-다크",
    prefs: { theme, tabs: [ids[0]] },
    list: base.list.map((r, i) => (i === 0 ? { ...r, status: "waiting", live: waitingLive } : r)),
    conversations: runThread(),
  })),
  ...["light", "dark"].map((theme) => ({
    name: theme === "light" ? "계획-연결도구" : "계획-연결도구-다크",
    prefs: { theme, tabs: [ids[0]], confirm: "trust" },
    list: base.list.map((r, i) => (i === 0 ? { ...r, status: "waiting", live: waitingLive } : r)),
    conversations: toolThread(false),
  })),
  {
    name: "계획-연결도구-모두",
    prefs: { theme: "light", tabs: [ids[0]], confirm: "trust" },
    list: base.list.map((r, i) => (i === 0 ? { ...r, status: "waiting", live: waitingLive } : r)),
    conversations: toolThread(true),
  },
  {
    name: "계획-연결도구-메시지만",
    prefs: { theme: "light", tabs: [ids[0]], confirm: "trust" },
    list: base.list.map((r, i) => (i === 0 ? { ...r, status: "waiting", live: waitingLive } : r)),
    conversations: toolThread(false, true),
  },
  ...["light", "dark"].map((theme) => ({
    name: theme === "light" ? "계획-긴글" : "계획-긴글-다크",
    prefs: { theme, tabs: [ids[0]] },
    list: base.list.map((r, i) => (i === 0 ? { ...r, status: "waiting", live: waitingLive } : r)),
    conversations: longPlanThread(),
  })),
  ...["light", "dark"].map((theme) => ({
    name: theme === "light" ? "계획-지울파일" : "계획-지울파일-다크",
    prefs: { theme, tabs: [ids[0]] },
    list: base.list.map((r, i) => (i === 0 ? { ...r, status: "waiting", live: waitingLive } : r)),
    conversations: planThread(),
  })),
  ...["light", "dark"].map((theme) => ({
    name: theme === "light" ? "첨부-읽음" : "첨부-읽음-다크",
    prefs: { theme, tabs: [ids[0]] },
    conversations: readThread(),
  })),
  // 첫 실행(이슈 172): 대화가 하나도 없는 시작 화면과, 폴더를 고른 뒤 빈 대화
  ...["light", "dark"].map((theme) => ({
    name: theme === "light" ? "시작-처음" : "시작-처음-다크",
    prefs: { theme, tabs: [] },
    list: [],
  })),
  ...["light", "dark"].map((theme) => ({
    name: theme === "light" ? "빈대화" : "빈대화-다크",
    prefs: { theme, tabs: [ids[0]] },
    conversations: { [ids[0]]: { ...conv0, messages: [], live: null, can_revert: false, draft: "" } },
  })),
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
  // Claude 데스크톱 앱 대화 복사본(이슈 407): 줄에 '데스크톱 앱' 표시
  {
    name: "목록-데스크톱앱",
    prefs: { theme: "light", tabs: [ids[0]] },
    list: base.list.map((r, i) => (i === 1 ? { ...r, title: "주말 메뉴판 정리", desktop: true } : r)),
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
    conversations: thread(view("error", "요청 확인 실패", "연결이 끊겨서 멈췄어요. 인터넷 연결을 확인하고 다시 보내 주세요.", { fault: { cause: "network", title: "연결이 끊겨서 멈췄어요", todo: "인터넷 연결을 확인하고 다시 보내 주세요.", raw: "getaddrinfo ENOTFOUND api.anthropic.com" } })),
  },
  // 새로 만든 파일을 골라 되돌린 뒤(이슈 469): 없어진 파일은 엔진이 빼고 준다
  {
    name: "대화-되돌린파일",
    prefs: { theme: "light", tabs: [ids[0]] },
    conversations: (() => {
      const c = thread(
        view("answer", "답변", "", { html: "<p>가게 소개 페이지를 만들고 가격을 고쳤어요.</p>" }),
        view("summary", "변경 요약", "", { head: "1개를 만들고, 1개를 수정했어요.", changes: [{ tag: "new", path: "index.html", gone: true }, { tag: "mod", path: "메뉴.md" }], files: [] }),
        view("revert", "되돌리기", "고른 파일 1개를 되돌렸어요."),
      );
      return { [ids[0]]: { ...c[ids[0]], can_revert: true, last_card: 2 } };
    })(),
  },
  // 직접 멈춘 요청(이슈 469): 확인하는 중에 멈춤 / 파일을 바꾸다가 멈춤 / 멈춘 단계가 든 작업 내역
  ...["요청", "요청-다크", "바꾸는중"].map((kind) => ({
    name: `대화-멈춤-${kind}`,
    prefs: { theme: kind.endsWith("다크") ? "dark" : "light", tabs: [ids[0]] },
    conversations: (() => {
      const stopped = "중지했어요. 이 단계는 끝까지 하지 않았어요.";
      const log = (stage) => ({ ...view("log", "작업 내역"), log: { stage, model: "기본 모델", seconds: 12, failed: true, items: [], tokens: 0 } });
      const fault = { cause: "stop", title: "여기서 멈췄어요", todo: "", raw: "" };
      if (kind !== "바꾸는중") return thread(log("요청 확인"), view("error", "요청 확인 실패", stopped, { fault }));
      const c = thread(
        { ...log("구현") }, view("report", "구현", stopped, { fault }),
        view("report", "보안 검토", stopped, { fault }),
        view("summary", "변경 요약", "", { head: "1개를 수정했어요.", changes: [{ tag: "mod", path: "메뉴.md" }], files: [] }),
      );
      c[ids[0]].can_revert = true;
      return c;
    })(),
  })),
  {
    // 새 대화(이슈 483): 폴더 고르기 목록을 펼치고 새 폴더 이름 칸까지 연 모습
    name: "시작-폴더메뉴",
    prefs: { theme: "light", tabs: [ids[0]] },
    act: async (page) => {
      await page.keyboard.press("Meta+n");
      await page.locator(".where .chip").click();
      await page.getByRole("button", { name: "새 폴더 만들기" }).click();
      await page.getByLabel("새 폴더 이름").fill("가게 홈페이지"); // 누르자마자 메뉴가 닫히면 여기서 실패한다
      await page.waitForTimeout(300);
    },
  },
  {
    // 폴더를 고르지 않고 보낸 직후(이슈 483)
    name: "시작-폴더묻기",
    prefs: { theme: "light", tabs: [ids[0]] },
    act: async (page) => {
      await page.keyboard.press("Meta+n");
      await page.getByRole("textbox", { name: "요청 입력" }).fill("가게 소개 페이지를 만들어 줘");
      await page.getByRole("button", { name: "보내기", exact: true }).click();
      await page.getByText("어느 폴더에서 할까요?").waitFor();
      await page.waitForTimeout(300);
    },
  },
  {
    // 기록 남기지 않는 새 대화에서 '/' 스킬 목록: 가운데 놓인 입력창에서도 잘리지 않아야 한다(이슈 483)
    name: "시작-비밀-스킬",
    prefs: { theme: "light", tabs: [ids[0]] },
    mocks: { ext_list: { items: ["글 다듬기", "보고서 정리", "표 만들기", "번역", "회의록", "사진 설명"].map((name) => ({ kind: "스킬", name, on: true, description: `${name}에 쓰는 스킬이에요`, path: `/x/${name}` })), unread: [] } },
    act: async (page) => {
      await page.getByRole("button", { name: /새 대화/ }).first().click();
      await page.getByRole("menuitem", { name: /기록 남기지 않는 대화/ }).click();
      await page.getByRole("textbox", { name: "요청 입력" }).pressSequentially("/");
      await page.getByRole("listbox").waitFor();
      await page.waitForTimeout(300);
    },
  },
  {
    // 로그인 오류 카드에서 '로그인하기': 입력창 위에 로그인 칸이 뜬다(이슈 483)
    name: "대화-로그인칸",
    prefs: { theme: "light", tabs: [ids[0]] },
    conversations: thread(view("error", "요청 확인 실패", "", { fault: { cause: "login", title: "로그인이 필요해요", todo: "로그인한 뒤 다시 보내 주세요.", raw: "Error: Not logged in" } })),
    act: async (page) => {
      await page.getByRole("button", { name: "로그인하기" }).click();
      await page.waitForTimeout(300);
    },
  },
  {
    // 확인을 기다리는 중 글을 적은 모습: 보내기 버튼이 '계획 수정'이라고 말한다(이슈 483)
    name: "계획-수정글",
    prefs: { theme: "light", tabs: [ids[0]] },
    list: base.list.map((r, i) => (i === 0 ? { ...r, status: "waiting", live: waitingLive } : r)),
    conversations: planThread(),
    act: async (page) => {
      await page.getByRole("textbox", { name: "요청 입력" }).fill("가격은 그대로 두고 라떼만 바꿔 줘");
      await page.waitForTimeout(300);
    },
  },
  {
    name: "대화-로그인필요",
    prefs: { theme: "dark", tabs: [ids[0]] },
    conversations: thread(view("error", "요청 확인 실패", "", { fault: { cause: "login", title: "로그인이 필요해요", todo: "로그인한 뒤 다시 보내 주세요.", raw: "Error: Not logged in" } })),
  },
  {
    name: "대화-진행",
    prefs: { theme: "light", tabs: [ids[0]] },
    conversations: working(),
  },
  {
    name: "대화-진행-다크",
    prefs: { theme: "dark", tabs: [ids[0]] },
    conversations: working(),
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
  // 파일을 바꾸다가 한도에 걸림(이슈 481): 설계는 끝났고 구현이 메뉴.md 까지 바꾼 뒤 멈춤. 엔진은 한도 카드를 변경 요약보다 먼저 남긴다
  ...["", "-다크"].map((dark) => ({
    name: `대화-한도-바꾸는중${dark}`,
    prefs: { theme: dark ? "dark" : "light", tabs: [ids[0]] },
    conversations: (() => {
      const raw = "Claude AI usage limit reached";
      const fault = { cause: "limit", title: "사용량 한도에 걸렸어요", todo: "", raw };
      const log = (stage, failed) => ({ ...view("log", "작업 내역"), log: { stage, model: "기본 모델", seconds: 41, failed, items: [], tokens: 0 } });
      const c = thread(
        view("plan", "변경 계획", "", { html: "<ul><li>메뉴.md: 겨울 메뉴 세 가지와 소개 글을 넣어요.</li><li>가격표.csv: 새 메뉴 가격을 더해요.</li></ul>" }),
        log("설계", false), view("report", "설계", "메뉴.md 를 먼저 고치고 가격표.csv 를 맞춰요."),
        log("구현", true), view("report", "구현", "사용량 한도에 걸렸어요.", { fault }),
        view("limit", "한도", JSON.stringify({ service: "Claude Code", resets_at: in2h() })),
        view("summary", "변경 요약", "", { head: "1개를 수정했어요.", changes: [{ tag: "mod", path: "메뉴.md" }], files: [] }),
      );
      c[ids[0]].can_revert = true;
      return c;
    })(),
  })),
  {
    name: "대화-판",
    prefs: { theme: "light", tabs: [ids[0]] },
    conversations: (() => {
      const t = thread(view("answer", "답변", "다듬은 글이에요.", { html: "<p>다듬은 글이에요. 손님이 편하게 머물다 가는 동네 가게예요.</p>" }));
      t[ids[0]].messages[0] = { ...t[ids[0]].messages[0], versions: 2, at: 1 };
      return t;
    })(),
  },
  // 대화 상태 칸(이슈 300): 맥락이 길어지는 중(65%)이고 두 단계에서 토큰을 쓴 대화
  ...["light", "dark"].map((theme) => ({
    name: theme === "light" ? "패널-대화상태" : "패널-대화상태-다크",
    prefs: { theme, tabs: [ids[0]] },
    conversations: (() => {
      const lg = (stage, tokens, cost) => view("log", "작업 내역", "", { log: { stage, seconds: 12, tokens, cost, items: [], denied: [], failed: false } });
      const t = thread(lg("답", 1200, 0.004), lg("구현", 3400, 0.31), view("answer", "답변", "메뉴판을 만들었어요.", { html: "<p>메뉴판을 만들었어요.</p>" }));
      t[ids[0]] = { ...t[ids[0]], length: 1, context: [6500, 10000] };
      return t;
    })(),
    act: async (page) => {
      await openTab(page, "status");
    },
  })),
  // 진행 상황 칸의 할 일(이슈 328): 할 일 하나를 '시작'한 직후(진행 중 2·할 일 1·완료 1)
  (() => {
    const items = (second) => [
      { id: "1", text: "메뉴판에 가격 넣기", state: "doing", created: 1 },
      { id: "2", text: "가게 사진 크기 줄이기", state: second, created: 2 },
      { id: "4", text: "영업시간 안내 넣기", state: "todo", created: 4 },
      { id: "3", text: "소개 글 다듬기", state: "done", created: 3 },
    ];
    return {
      name: "패널-할일",
      prefs: { theme: "light", tabs: [ids[0]] },
      mocks: {
        progress_get: { items: items("todo"), suggestions: [] },
        progress_move: { items: items("doing"), suggestions: [] },
        send: "now",
      },
      act: async (page) => {
        await openTab(page, "progress");
        await page.getByRole("button", { name: /'가게 사진 크기 줄이기' AI 에게 맡기기|Let the AI do it: '가게 사진/ }).click();
        await page.waitForTimeout(300);
      },
    };
  })(),
  // 대화를 올려 보는 중(이슈 303): 스크롤 막대 없이 '최신 메시지로' 버튼이 뜬다
  {
    name: "대화-최신으로",
    prefs: { theme: "light", tabs: [ids[0]] },
    act: async (page) => {
      await page.evaluate(() => {
        const el = document.querySelector(".thread");
        if (el) el.scrollTop = 0;
      });
      await page.waitForTimeout(300);
    },
  },
  // 할 일 글이 길 때(이슈 303): 글이 버튼에 밀려 좁게 꺾이지 않는지
  {
    name: "패널-할일-긴글",
    prefs: { theme: "light", tabs: [ids[0]] },
    mocks: {
      progress_get: {
        items: [
          { id: "1", text: "첫 답에서 물었던 카페 이름·주소·영업시간·연락처를 정하거나, 예시 값으로 채울지 정해요.", state: "todo", created: 1 },
          { id: "2", text: "이 폴더에 `index.html`과 `style.css`로 메뉴·위치 두 구역짜리 첫 화면을 만들어요.", state: "todo", created: 2 },
          { id: "3", text: "메뉴와 가격 목록을 정리해요(사진을 넣을지도 함께 정해요).", state: "done", created: 3 },
        ],
        suggestions: [],
      },
    },
    act: async (page) => {
      await openTab(page, "progress");
      await page.waitForTimeout(300);
    },
  },
  // 생각 과정 보기(#132): 작업 내역을 펼치고 생각 줄 하나를 펼친 모습
  {
    name: "대화-생각",
    prefs: { theme: "light", tabs: [ids[0]] },
    conversations: thread(
      view("log", "작업 내역", "", {
        log: {
          stage: "요청 확인", seconds: 14, tokens: 3200, cost: 0, denied: [], failed: false,
          items: [
            { kind: "생각", detail: "소개 글의 톤부터 정하자. 동네 가게라 친근한 말투가 맞겠다.\n문장은 짧게 끊고, 영업시간과 대표 메뉴를 앞에 둔다.\n과장된 표현(최고·유일)은 빼고 손님이 겪을 일을 적는다." },
            { kind: "읽기", detail: "소개.md" },
            { kind: "에이전트", detail: "writer: 소개 글 다듬기", id: "t1", done: true },
          ],
        },
      }),
      view("answer", "답변", "다듬은 글이에요.", { html: "<p>다듬은 글이에요. 손님이 편하게 머물다 가는 동네 가게예요.</p>" }),
    ),
    act: async (page) => {
      await page.getByRole("button", { name: /작업 내역/ }).first().click();
      // 수정 전 화면(전 캡처)에는 접힘 칸이 없다
      const think = page.locator("details.think summary");
      if (await think.count()) await think.first().click();
      await page.waitForTimeout(200);
    },
  },
  // 일하는 도우미 목록(#132): 하위 에이전트 둘 중 하나가 아직 작업 중
  {
    name: "대화-도우미",
    prefs: { theme: "light", tabs: [ids[0]] },
    conversations: (() => {
      const t = thread();
      t[ids[0]].live = {
        status: "running", stage: "요청 확인", step: 0, steps: 0, note: "", plan: [], started: Math.floor(Date.now() / 1000) - 42,
        activities: [
          { kind: "생각", detail: "자료를 나눠 찾게 하자. 가격은 한 명, 후기는 한 명." },
          { kind: "에이전트", detail: "researcher: 주변 가게 가격 찾기", id: "a1", done: true },
          { kind: "에이전트", detail: "researcher: 손님 후기 모으기", id: "a2" },
          { kind: "에이전트", detail: "writer: 비교표 초안", id: "a3" },
        ],
      };
      return t;
    })(),
  },
  // 작업 중에 다음 요청 맡겨 두기(이슈 208): 도는 중, 대기열 하나, 입력창에 다음 요청을 적는 중
  ...["light", "dark", "held"].map((theme) => ({
    name: { light: "대기열", dark: "대기열-다크", held: "대기열-멈춤" }[theme],
    prefs: { theme: theme === "dark" ? "dark" : "light", tabs: [ids[0]] },
    conversations: (() => {
      if (theme === "held") {
        const t = thread(view("error", "요청 확인", "로그인과 모델 설정을 확인하세요."));
        t[ids[0]].queued = { items: [{ text: "메뉴판에 가격표도 넣어 줘", files: 0 }, { text: "사진은 가로로 두 장씩 놓아 줘", files: 2 }], held: true };
        return t;
      }
      const t = thread();
      t[ids[0]].live = {
        status: "running", stage: "구현", step: 2, steps: 4, note: "", plan: ["설계", "구현", "유지보수", "보안 검토"], started: Math.floor(Date.now() / 1000) - 95,
        activities: [{ kind: "편집", detail: "index.html" }],
      };
      t[ids[0]].queued = { items: [{ text: "메뉴판에 가격표도 넣어 줘", files: 0 }], held: false };
      return t;
    })(),
    act: async (page) => {
      if (theme === "held") return;
      await page.getByRole("textbox").first().fill("사진은 가로로 두 장씩 놓아 줘");
      await page.waitForTimeout(150);
    },
  })),
  // 보기 버튼(#120 P1-3): AI 가 고를 것을 물은 마지막 답
  ...["light", "dark"].map((theme) => ({
    name: theme === "light" ? "대화-보기" : "대화-보기-다크",
    prefs: { theme, tabs: [ids[0]] },
    conversations: thread(
      view("answer", "답변", "어떤 말투가 좋을까요?", {
        html: "<p>소개 글을 두 가지 말투로 다듬을 수 있어요. 어떤 말투가 좋을까요?</p>",
        choices: ["따뜻하고 다정한 말투", "짧고 단정한 말투", "두 가지 다 보여 줘"],
      }),
    ),
  })),
  // 공유 갈래를 펼친 대화 메뉴(이슈 403)
  {
    name: "대화메뉴-공유",
    prefs: { theme: "light", tabs: [ids[0]] },
    act: async (page) => {
      await page.getByRole("button", { name: /메뉴$/ }).first().click();
      await page.getByRole("menuitem", { name: "공유…" }).click();
      await page.waitForTimeout(300);
    },
  },
  // 창 상자(이슈 427): 다른 장면에 없는 창을 하나씩 연다. 공용 부품(Dialog.svelte)을 고치면 `pnpm shots 창-` 으로 함께 본다
  ...[
    ["공유", shareMenu("결과 공유"), { share_list: { files: [{ rel: "메뉴.md", size: 1800, secret: false, why: null }, { rel: "사진/가게 앞.png", size: 482000, secret: false, why: null }, { rel: ".env", size: 90, secret: true, why: "name" }], cut: false, partial: false } }],
    ["꾸러미", shareMenu("팀 꾸러미"), { pack_choices: { guide: true, skills: [{ name: "menu-writer", description: "메뉴 소개 글을 가게 말투로 써요" }], links: ["notion"] } }],
    ["시간마다", plusMenu("정해진 시간마다 돌리기"), { schedule_list: [{ id: "j1", chat: ids[0], text: "어제 리뷰를 모아 정리해 줘", repeat: "weekdays", hour: 9, minute: 0, weekday: 1, on: true, created: 0, last: null, when: "평일 오전 9:00", next: null }] }],
    ["가져오기", plusMenu("쓰던 도구의 대화 가져오기"), { import_list: [{ key: "k1", tool: "Claude Code", title: "메뉴판 문구 다듬기", when: 1765000000, asks: 4 }, { key: "k2", tool: "Codex", title: "가격표 합계 고치기", when: 1764000000, asks: 2 }] }],
    ["여러안", plusMenu("여러 안 받기"), {}],
    ["넣기", (page) => page.getByRole("button", { name: "원래 폴더에 넣기" }).first().click(), { workspace_plan: { origin_name: "2026 메뉴와 가격표", files: [{ path: "메뉴.md", kind: "modified", conflict: false }, { path: "가격표.csv", kind: "added", conflict: false }] } }, (() => {
      const c = thread(view("answer", "답변", "", { html: "<p>안 2 로 메뉴판을 바꿨어요.</p>" }));
      c[ids[0]].workspace = { label: "안 2", origin: "/x/2026 메뉴와 가격표", origin_name: "2026 메뉴와 가격표" };
      return c;
    })()],
    ["다시보내기", (page) => page.getByRole("button", { name: "다시 보내기" }).click(), {}, (() => {
      const c = thread(
        view("summary", "변경 요약", "", { head: "1개를 수정했어요.", changes: [{ tag: "mod", path: "메뉴.md" }], files: [{ name: "메뉴.md", path: "/x/메뉴.md", image: false }] }),
        view("error", "요청 확인 실패", "연결이 끊겼어요."),
      );
      c[ids[0]].can_revert = true;
      return c;
    })()],
    ["확인", async (page) => {
      await page.getByRole("button", { name: /메뉴$/ }).first().click();
      await page.getByRole("menuitem", { name: "지우기" }).click();
    }, {}],
  ].map(([name, open, mocks, conversations]) => ({
    name: `창-${name}`,
    prefs: { theme: "light", tabs: [ids[0]] },
    mocks,
    ...(conversations ? { conversations } : {}),
    act: async (page) => {
      await open(page);
      await page.locator("[role=dialog][aria-modal], [role=alertdialog]").waitFor();
      await page.waitForTimeout(400);
    },
  })),
  // 대화 줄 ⋯ 메뉴(이슈 137 에서 '폴더 지침'을 추가)
  {
    name: "대화메뉴",
    prefs: { theme: "light", tabs: [ids[0]] },
    act: async (page) => {
      await page.locator(".more").first().click();
      await page.waitForTimeout(200);
    },
  },
  // 읽기만 폴더(이슈 140): 패널이 접힌 좁은 창에서도 입력창 위에 안내가 보인다
  {
    name: "읽기만-입력창",
    prefs: { theme: "light", tabs: [ids[0]] },
    mocks: { folder_guide_get: { ...defaults.folder_guide_get, guide: { ...defaults.folder_guide_get.guide, readonly: true } } },
  },
  // 폴더 지침 창(이슈 137): 오른쪽 파일 패널 머리의 '폴더 지침'을 누르고 미리 보기를 펼친 모습
  ...["light", "dark"].map((theme) => ({
    name: theme === "light" ? "폴더지침" : "폴더지침-다크",
    prefs: { theme, tabs: [ids[0]] },
    // 읽기만을 켠 폴더(이슈 140): 창의 체크, 패널 머리 '읽기만', 입력창 위 안내
    mocks: { folder_guide_get: { ...defaults.folder_guide_get, guide: { ...defaults.folder_guide_get.guide, readonly: true } } },
    act: async (page) => {
      const btn = page.getByRole("button", { name: /^폴더 지침/ });
      if (await btn.count()) {
        await btn.first().click();
      } else {
        // 좁은 창은 오른쪽 패널이 숨어서 대화 줄 ⋯ 메뉴로 연다
        await page.locator(".more").first().click();
        await page.getByRole("menuitem", { name: "폴더 지침" }).click();
      }
      await page.getByText("AI 에게 이렇게 전해요").click();
      await page.evaluate(() => document.querySelector(".preview pre")?.scrollIntoView({ block: "end" }));
      await page.waitForTimeout(300);
    },
  })),
  // 앱 안 설치·로그인(이슈 124): 입력창 위 안내 띠와 설정 › 일반
  ...[["설치필요", "missing"], ["로그인필요", "logged_out"]].flatMap(([name, readiness]) => [
    {
      name: `띠-${name}`,
      prefs: { theme: "light", tabs: [ids[0]] },
      conversations: { [ids[0]]: { ...conv0, messages: [], live: null, can_revert: false, draft: "" } },
      mocks: { readiness },
    },
    { name: `설정-${name}`, prefs: { theme: "dark", tabs: ["settings"] }, mocks: { readiness } },
  ]),
  {
    name: "설정-일반",
    prefs: { theme: "light", tabs: ["settings"] },
  },
  // 세 번째 AI 서비스 Gemini CLI(이슈 253): 설정 › 일반 목록, 설정 › 사용량(한도 없음), 입력창 위 안내 띠
  ...[["설정-일반-gemini", "general"], ["설정-사용량-gemini", "usage"]].map(([name, page]) => ({
    name,
    prefs: { theme: "light", tabs: ["settings"] },
    mocks: {
      services: GEMINI_SERVICES,
      usage_get: { today: 0, week: 0, week_cost: 0, limits: [{ service: "claude", at: Math.floor(Date.now() / 1000) - 300, windows: [{ name: "5시간", used: 42, resets_at: in2h() }] }] },
    },
    act: async (page2) => {
      if (page === "general") return;
      await page2.getByRole("button", { name: /^(사용량|Usage)$/ }).first().click();
      await page2.waitForTimeout(300);
      await page2.evaluate(() => {
        const h = [...document.querySelectorAll("h3")].find((e) => e.textContent?.includes("Gemini CLI"));
        h?.scrollIntoView({ block: "start" });
      });
      await page2.waitForTimeout(200);
    },
  })),
  // Node.js 가 낮으면 'Node.js 설치하기'가 먼저(이슈 404)
  {
    name: "띠-gemini-노드필요",
    prefs: { theme: "light", tabs: [ids[0]], service: "Gemini CLI" },
    conversations: { [ids[0]]: { ...conv0, messages: [], live: null, can_revert: false, draft: "" } },
    mocks: { readiness: "missing", services: GEMINI_SERVICES, prereq_status: { node: "v18.20.4", node_major: 18, chrome: true, node_installable: true, git_installable: true } },
  },
  ...[["설치필요", "missing"], ["로그인필요", "logged_out"]].map(([name, readiness]) => ({
    name: `띠-gemini-${name}`,
    prefs: { theme: "light", tabs: [ids[0]], service: "Gemini CLI" },
    conversations: { [ids[0]]: { ...conv0, messages: [], live: null, can_revert: false, draft: "" } },
    mocks: { readiness, services: GEMINI_SERVICES },
  })),

  // 계정 여러 개(이슈 252): 설정 › 일반 계정 목록, 입력창 계정 칸, 설정 › 사용량 계정별
  // '-긴메일' 은 기본 계정 메일이 길고 Codex 기본 계정이 로그인 전인 경우(이슈 324)
  ...[["설정-일반-계정", "general"], ["설정-사용량-계정", "usage"], ["설정-일반-계정-긴메일", "general", true], ["설정-사용량-계정-긴메일", "usage", true]].map(([name, page, long]) => ({
    name,
    prefs: { theme: "light", tabs: ["settings"] },
    mocks: {
      accounts_get: ACCOUNTS,
      readiness: long
        ? { $by: "service", map: { Codex: "logged_out" }, else: "ready" }
        : { $by: "account", map: { [ACCOUNTS[1].id]: "logged_out" }, else: "ready" },
      whoami: { $by: "service", map: { "Claude Code": { $by: "account", map: { [ACCOUNTS[0].id]: { name: "work@example.com", plan: "team" } }, else: { name: long ? "very.long.name.for.testing@subdomain.example.com" : "cafe@example.com", plan: "max" } } }, else: null },
      usage_get: { today: 0, week: 0, week_cost: 0, limits: ACCOUNT_LIMITS() },
    },
    act: async (page2) => {
      await page2.waitForTimeout(300);
      if (page === "general") {
        await page2.evaluate(() => {
          const h = [...document.querySelectorAll("h3")].find((e) => /^(계정|Accounts?)$/.test(e.textContent?.trim() ?? ""));
          h?.scrollIntoView({ block: "start" });
        });
      } else {
        await page2.getByRole("button", { name: /^(사용량|Usage)$/ }).first().click();
        await page2.waitForTimeout(300);
      }
      await page2.waitForTimeout(200);
    },
  })),
  {
    name: "입력창-계정",
    prefs: { theme: "light", tabs: [ids[0]], accounts: { "Claude Code": ACCOUNTS[0].id } },
    conversations: { [ids[0]]: { ...conv0, messages: [], live: null, can_revert: false, draft: "" } },
    mocks: { accounts_get: ACCOUNTS, usage_get: { today: 0, week: 0, week_cost: 0, limits: ACCOUNT_LIMITS() } },
  },
  // 입력창 아래 설정 팝업(이슈 290): 버튼을 눌러 연 모습. 모델 설명이 보이게 모델 둘
  ...[["입력창-설정팝업", "light"], ["입력창-설정팝업-다크", "dark"]].map(([name, theme]) => ({
    name,
    prefs: { theme, tabs: [ids[0]], accounts: { "Claude Code": ACCOUNTS[0].id } },
    conversations: { [ids[0]]: { ...conv0, messages: [], live: null, can_revert: false, draft: "" } },
    mocks: {
      accounts_get: ACCOUNTS,
      models: [
        { label: "기본 모델", value: null, hint: "서비스가 정한 모델을 써요." },
        { label: "Opus (최신)", value: "opus", hint: "가장 똑똑해요. 어려운 일에 좋아요." },
        { label: "Haiku (최신)", value: "haiku", hint: "가장 빨라요. 짧은 일에 좋아요." },
      ],
    },
    act: async (page) => {
      await page.getByRole("button", { name: /^(요청 설정|Request settings)/ }).click();
      await page.waitForTimeout(250);
    },
  })),

  // 설정 › 화면(이슈 246): 테마·언어
  {
    name: "설정-화면",
    prefs: { theme: "light", tabs: ["settings"] },
    act: async (page) => {
      await page.getByRole("button", { name: /^(화면|Display)$/ }).first().click();
      await page.waitForTimeout(200);
    },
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
  // 목록 위계(이슈 327): 폴더 → 대화 → 딸린 대화(여러 안)와 줄마다 상태 아이콘, 저장 기록이 있는 폴더 아이콘
  ...["light", "dark"].map((theme) => ({
    name: theme === "light" ? "목록-위계" : "목록-위계-다크",
    prefs: { theme, tabs: [ids[0]] },
    list: (() => {
      const [a, b, c] = rowStates(base.list);
      const kid = (n, status, live = null) => ({
        ...a, id: `kid-${n}`, title: `${a.title} (안 ${n})`, folder: `/Users/me/Library/Calcifer/spaces/w${n}/${a.folder_name}`, folder_name: a.folder_name,
        status, live, parent: a.id, origin: a.folder, origin_name: a.folder_name, label: `안 ${n}`,
      });
      return [{ ...a, repo: true }, kid(1, "running", a.live), kid(2, "unread"), kid(3, "idle"), b, { ...c, status: "unread" }];
    })(),
  })),
  // 폴더 묶음(이슈 363): 한 상위 폴더 안의 작업 폴더는 그 폴더 아래로, 같은 부모의 형제 둘은 부모 이름으로 묶는다.
  // 문서/Calcifer(새 폴더 기본 자리)는 넓은 폴더라 그 안의 폴더는 묶지 않는다
  ...["light", "dark"].map((theme) => ({
    name: theme === "light" ? "폴더-묶음" : "폴더-묶음-다크",
    prefs: { theme, tabs: [ids[0]] },
    list: folderRows(),
  })),
  // 접기 기억(이슈 383): 지난번에 접어 둔 하위 폴더 둘은 다시 켜도 접혀 있다
  {
    name: "폴더-접기기억",
    prefs: { theme: "light", tabs: [ids[0]], folded: ["sub#/Users/me/Desktop/가게/메뉴판", "sub#/Users/me/Projects/웹/쇼핑몰"] },
    list: folderRows(),
  },
  // Esc 로 멈추기(이슈 326·338): 작업 중에 창·메뉴·입력 칸을 Esc 로 닫아도 일은 멈추지 않고,
  // 아무것도 떠 있지 않을 때만 멈춘다. 실제 브라우저에서만 드러난다(닫힌 창이 화면에서 사라진 뒤 키가 window 에 닿는다).
  // 어긋나면 오류로 끝난다: `pnpm shots Esc-멈추기`
  {
    name: "Esc-멈추기",
    prefs: { theme: "light", tabs: [ids[0]] },
    list: base.list.map((r, i) => (i === 0 ? { ...r, status: "running", live: { stage: "구현", step: 2, steps: 3, started: now0() - 75 } } : r)),
    conversations: browsingThread(),
    mocks: { share_list: { files: [], skipped: 0, truncated: false } },
    act: async (page) => {
      const stops = () => page.evaluate(() => window.__CALCIFER_UNKNOWN__.filter((c) => c === "stop").length);
      const esc = async (what, want) => {
        await page.waitForTimeout(250);
        await page.keyboard.press("Escape");
        await page.waitForTimeout(250);
        const got = await stops();
        if (got !== want) throw new Error(`Esc(${what}): 멈추기 호출 ${got}회, 기대 ${want}회`);
        console.log(`  Esc(${what}): 멈추기 호출 ${got}회`);
      };
      const menu = async (item) => {
        await page.getByRole("button", { name: /메뉴$/ }).first().click();
        // 공유 갈래는 '공유…' 한 단계 안에(이슈 403)
        if (["결과 공유", "링크 복사", "같은 와이파이로 보여 주기", "함께 쓰기", "팀 꾸러미", "클라우드로 넘기기"].includes(item)) await page.getByRole("menuitem", { name: "공유…" }).click();
        await page.getByRole("menuitem", { name: item }).click();
      };
      await page.locator("button[aria-haspopup=dialog]").first().click();
      await esc("사용량 창", 0);
      await menu("이름 바꾸기");
      await esc("대화 이름 바꾸는 칸", 0);
      await menu("결과 공유");
      await esc("결과 공유 창", 0);
      await page.getByRole("dialog", { name: "결과 공유" }).waitFor({ state: "detached" });
      await page.locator("textarea[data-esc-stop]").focus();
      await esc("요청 입력창", 1);
      await page.locator("body").click({ position: { x: 5, y: 300 } });
      await esc("아무것도 없을 때", 2);
    },
  },
  // 탭 줄(이슈 322): 폴더 셋에 대화 넷을 탭으로 열어 둔 모습. 지금 폴더(메뉴 폴더)의 탭만 보인다
  {
    name: "탭-폴더별",
    prefs: { theme: "light", tabs: [ids[0], "tab-extra", ids[1], ids[2]] },
    list: [base.list[0], { ...base.list[0], id: "tab-extra", title: "메뉴판 사진 고르기", status: "unread" }, ...base.list.slice(1)],
    conversations: { ...base.conversations, "tab-extra": { ...base.conversations[ids[0]], id: "tab-extra", title: "메뉴판 사진 고르기" } },
  },
  // 아래 여백(이슈 303): 오른쪽 패널을 맨 아래까지 내렸을 때 마지막 칸이 창 끝에 붙지 않는다
  {
    name: "여백-패널-아래",
    prefs: { theme: "light", tabs: [ids[0]] },
    mocks: {
      progress_get: {
        items: Array.from({ length: 9 }, (_, i) => ({ id: String(i), text: `할 일 ${i + 1}`, state: "todo", created: i })),
        suggestions: [],
      },
    },
    act: async (page) => {
      await openTab(page, "progress");
      await page.getByRole("region", { name: "할 일", exact: true }).waitFor();
      await page.evaluate(() => {
        for (const el of document.querySelectorAll("*")) if (el.scrollHeight > el.clientHeight + 4) el.scrollTop = el.scrollHeight;
      });
    },
  },
  // 확인 방식(이슈 149): 믿고 맡기기를 고르면 무엇이 되는지 설명이 바뀐다
  {
    name: "설정-확인방식",
    prefs: { theme: "light", tabs: ["settings"], confirm: "trust" },
    act: async (page) => {
      await page.evaluate(() => document.querySelector("#confirm-mode")?.scrollIntoView({ block: "center" }));
      await page.waitForTimeout(200);
    },
  },
  // 검토 결과 카드(이슈 149): 보안 검토가 꼽은 수정할 것과 '모두 수정'
  ...["light", "dark"].map((theme) => ({
    name: theme === "light" ? "검토결과" : "검토결과-다크",
    prefs: { theme, tabs: [ids[0]] },
    conversations: thread(
      view("log", "작업 내역", "", { log: { stage: "구현", seconds: 20, tokens: 0, cost: 0, denied: [], failed: false, items: [{ kind: "읽기", detail: "index.html" }] } }),
      view("report", "구현", "가게 소개 페이지 index.html 을 만들었어요.", { html: "<p>가게 소개 페이지 index.html 을 만들었어요.</p>" }),
      view("log", "작업 내역", "", { log: { stage: "보안 검토", seconds: 20, tokens: 0, cost: 0, denied: [], failed: false, items: [{ kind: "읽기", detail: "index.html" }] } }),
      view("report", "보안 검토", "확인: 입력 검증, 개인정보\n개선 필요: 두 가지", {
        html: "<p>확인: 입력 검증, 개인정보<br>개선 필요: 두 가지</p>",
        fixes: ["문의 양식이 받은 전화번호를 화면 아래에 그대로 보여 줘요", "외부 지도 스크립트를 주소 확인 없이 불러와요"],
      }),
    ),
  })),
  // README 캡처(#183): 설정 › 기억 · 도구 연결 · 스킬·에이전트(가짜 자료)
  ...[
    ["설정-기억", "기억", {
      memory_get: {
        on: true,
        notice: "",
        items: [
          { text: "설명은 짧게, 비유를 하나 섞어서", at: "2026-12-14T10:00:00+09:00", by: "ai" },
          { text: "표는 줄글보다 표로 보여 주기", at: "2026-12-15T09:30:00+09:00", by: "me" },
        ],
      },
    }],
    ["설정-도구연결", "도구 연결", {
      links_get: [
        {
          name: "notion", kind: "Notion", summary: "노션 페이지를 읽고 써요", enabled: true, source: "붙여 넣은 설정", transport: "stdio",
          tools: [
            { name: "search", description: "페이지 찾기", read_only: true },
            { name: "fetch", description: "페이지 읽기", read_only: true },
            { name: "create-pages", description: "새 페이지 만들기", read_only: false },
          ],
          read_tools: ["search", "fetch"], missing: [], values: ["ntn_••••"], unusual: false, needs_ok: false, program: "npx",
        },
        {
          name: "github", kind: "http", summary: "https://api.githubcopilot.com/mcp/", enabled: true, source: "붙여 넣은 설정", transport: "http",
          tools: [], read_tools: [], missing: [{ place: "header", key: "Authorization", label: "토큰", path: false }], values: [], unusual: false, needs_ok: false, program: "",
        },
        {
          name: "drive", kind: "Google Drive", summary: "드라이브 파일을 찾고 읽어요", enabled: true, source: "붙여 넣은 설정", transport: "http",
          tools: [], read_tools: [], missing: [{ place: "header", key: "Authorization", label: "열쇠", path: false }], values: [], unusual: false, needs_ok: false, program: "",
        },
      ],
    }],
    ["설정-스킬", "스킬·에이전트", {
      ext_list: {
        unread: [],
        items: [
          { kind: "스킬", name: "menu-price", description: "메뉴판 가격을 원 단위로 맞추고 표로 정리할 때 써요", path: "/Users/me/.claude/skills/menu-price/SKILL.md", scope: "모든 폴더", on: true, problems: [], linked: false },
          { kind: "스킬", name: "weekly-report", description: "", path: "/Users/me/.claude/skills/weekly-report/SKILL.md", scope: "모든 폴더", on: true, problems: ["언제 쓰는지 알려 주는 설명이 없어 AI 가 잘 꺼내 쓰지 못해요"], linked: false },
          { kind: "에이전트", name: "proofreader", description: "손님에게 보내는 글의 맞춤법과 말투를 살펴요", path: "/Users/me/카페/.claude/agents/proofreader.md", scope: "이 폴더", on: true, problems: [], linked: false },
        ],
      },
    }],
  ].map(([name, label, mocks]) => ({
    name,
    prefs: { theme: "light", tabs: ["settings"] },
    mocks,
    act: async (page) => {
      await page.getByRole("button", { name: label, exact: true }).click();
      await page.waitForTimeout(300);
    },
  })),
  // 토큰 받는 방법(이슈 325): 채울 칸이 있는 GitHub 연결 줄에 꼴이 다른 토큰을 넣은 모습
  // 연결 도우미(이슈 348): 카드의 '연결하기', 도우미 대화의 연결 칸
  {
    name: "설정-연결하기",
    prefs: { theme: "light", tabs: ["settings"] },
    act: async (page) => {
      await page.getByRole("button", { name: "도구 연결", exact: true }).click();
      await page.getByRole("button", { name: "연결하기" }).first().scrollIntoViewIfNeeded();
      await page.waitForTimeout(300);
    },
  },
  ...["light", "dark"].map((theme) => ({
    name: theme === "light" ? "대화-연결도우미" : "대화-연결도우미-다크",
    prefs: { theme, tabs: [ids[0]] },
    conversations: helperThread(),
    // 목록·탭 제목도 도우미 대화 이름으로(디자인 리뷰: 캡처에서 제목이 다른 대화로 찍혔음)
    list: base.list.map((r, i) => (i === 0 ? { ...r, title: "GitHub 연결 도우미", folder_name: "연결 도우미" } : r)),
    mocks: {
      links_get: [{
        name: "github", kind: "http", summary: "https://api.githubcopilot.com/mcp/", enabled: true, source: "붙여 넣은 설정", transport: "http",
        tools: [], read_tools: [], missing: [{ place: "header", key: "Authorization", label: "토큰", path: false }], values: [], unusual: false, needs_ok: false, program: "",
      }],
    },
  })),
  {
    name: "설정-토큰안내",
    prefs: { theme: "light", tabs: ["settings"] },
    mocks: {
      links_get: [{
        name: "github", kind: "http", summary: "https://api.githubcopilot.com/mcp/", enabled: true, source: "붙여 넣은 설정", transport: "http",
        tools: [], read_tools: [], missing: [{ place: "header", key: "Authorization", label: "토큰", path: false }], values: [], unusual: false, needs_ok: false, program: "",
      }],
    },
    act: async (page) => {
      await page.getByRole("button", { name: "도구 연결", exact: true }).click();
      const box = page.getByLabel("토큰");
      await box.fill("abc123");
      await box.evaluate((el) => el.closest(".card")?.scrollIntoView({ block: "end" }));
      await page.waitForTimeout(300);
    },
  },
  // 웹 검색 켜기·끄기(#127): 설정 › 일반 아래쪽
  {
    name: "설정-웹검색",
    prefs: { theme: "light", tabs: ["settings"] },
    act: async (page) => {
      await page.getByRole("button", { name: "웹·앱 쓰기" }).click();
      await page.waitForTimeout(200);
      await page.evaluate(() => document.querySelector("#web-search, .card:last-of-type")?.scrollIntoView({ block: "center" }));
      await page.waitForTimeout(200);
    },
  },
  // 앱 안 업데이트(이슈 251): 새 버전이 있을 때 설정 › 정보. 키가 없는 판은 '새 버전 받기'(릴리스 페이지), 있는 판은 '업데이트하고 다시 켜기'
  ...[
    ["설정-정보-새버전", false, "light"],
    ["설정-정보-업데이트", true, "light"],
    ["설정-정보-업데이트-다크", true, "dark"],
  ].map(([name, can, theme]) => ({
    name,
    prefs: { theme, tabs: ["settings"] },
    mocks: { update_check: { version: "9.0.0", url: "https://github.com/ESeungJun/calcifer/releases/tag/v9.0.0" }, update_can_install: can },
    act: async (page) => {
      await page.getByRole("button", { name: "정보", exact: true }).click();
      await page.waitForTimeout(300);
    },
  })),
  // 앱이 받아 둔 gh 의 새 버전(이슈 417): 설정 › 정보. 받는 중·실패는 화면 시험이 본다.
  // 누르기는 화면이 꺼진 맥에서도 되게 DOM 으로 한다
  ...["light", "dark"].map((theme) => ({
    name: theme === "light" ? "설정-정보-gh새버전" : "설정-정보-gh새버전-다크",
    prefs: { theme, tabs: ["settings"] },
    mocks: { update_can_install: true, gh_update_check: { now: "2.108.0", latest: "2.110.0" } },
    act: async (page) => {
      await page.getByRole("button", { name: "정보", exact: true }).evaluate((b) => b.click());
      await page.getByText("GitHub 저장소").waitFor();
      await page.waitForTimeout(300);
    },
  })),
  // 새 버전 미리 받아 두기(이슈 390): 뒤에서 받아 둔 뒤 다시 켤지 한 번 묻는다
  {
    name: "업데이트-물음",
    prefs: { theme: "light", tabs: [ids[0]] },
    list: base.list.map((r) => ({ ...r, status: r.status === "running" ? "idle" : r.status, live: null })),
    mocks: { update_check: { version: "9.0.0", url: "https://github.com/ESeungJun/calcifer/releases/tag/v9.0.0" }, update_can_install: true, update_prepare: "9.0.0" },
    act: (page) => page.getByText("다시 켜서 바꿀까요").waitFor(),
  },
  // 새 대화 화면(이슈 483): 다른 대화가 있을 때
  ...["light", "dark"].map((theme) => ({
    name: theme === "light" ? "시작-최근" : "시작-최근-다크",
    prefs: { theme, tabs: [ids[0]] },
    act: async (page) => {
      await page.keyboard.press("Meta+n");
      await page.waitForTimeout(300);
    },
  })),
  // + 메뉴(이슈 432): 왼쪽 '＋ 새 대화'를 누르면 무엇을 새로 만들지 고르는 메뉴가 열린다
  ...["light", "dark"].map((theme) => ({
    name: theme === "light" ? "새대화-메뉴" : "새대화-메뉴-다크",
    prefs: { theme, tabs: [ids[0]] },
    act: async (page) => {
      await page.getByRole("button", { name: /새 대화$/ }).first().click();
      await page.waitForTimeout(300);
    },
  })),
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

// 확인 방식의 두 설명(이슈 483)
scenes.push({
  ...scenes.find((s) => s.name === "설정-일반"),
  name: "설정-확인방식",
  act: async (page) => {
    await page.locator("#confirm-mode").evaluate((e) => e.scrollIntoView({ block: "center" }));
    await page.waitForTimeout(200);
  },
});

// 클라우드로 넘기기에서 로그인이 남은 때, 연결 설정을 펼친 모습(이슈 483)
{
  const cloud = scenes.find((s) => s.name === "클라우드-준비");
  scenes.push({
    ...cloud,
    name: "클라우드-로그인",
    mocks: { ...cloud.mocks, ...cloudMocks({ problems: ["클라우드는 claude.ai 계정(Pro·Max·Team 등)으로 로그인했을 때만 써요. 지금은 다른 방식(API 키 등)으로 로그인돼 있으니 claude.ai 계정으로 로그인해 주세요."], record: false, login: true, branch: "main", web: "https://github.com/someone/cafe", list: [] }) },
  });
  const links = scenes.find((s) => s.name === "설정-도구연결");
  scenes.push({
    ...links,
    name: "설정-연결펼침",
    act: async (page) => {
      await links.act(page);
      await page.locator("details.other summary").click();
      await page.locator("details.other").scrollIntoViewIfNeeded();
      await page.waitForTimeout(200);
    },
  });
}

// 오른쪽 패널의 여덟 칸이 모두 뜬 때(이슈 442): 단추가 서로 겹치지 않아야 한다
{
  const { act: _, ...many } = scenes.find((s) => s.name === "검토요청-신호등");
  scenes.push({
    ...many,
    name: "패널-여덟칸",
    mocks: { ...many.mocks, phone_list: [{ kind: "android", id: "e", name: "P" }], run_panel: { buttons: [{ name: "a", cmd: "b" }], suggested: [], needs_prep: false, status: { running: false } } },
    act: async (page) => {
      await openTab(page, "reviews");
      // 네 번째 이름이 '…'로 잘리지 않는지(이슈 483). 이름 넷이 다 잘리지 않아야 한다
      for (const at of Object.keys(TAB_NAMES)) {
        await openTab(page, "changes");
        await openTab(page, at);
        const cut = await page.locator(".rp .vn").evaluate((el) => el.scrollWidth - el.clientWidth);
        if (cut > 0) throw new Error(`${at} 이름이 ${cut}px 잘려요`);
      }
      await openTab(page, "reviews");
      await page.waitForTimeout(300);
    },
  });
}

// 오른쪽 패널의 '더 보기'(이슈 483): 남은 일 점, 메뉴 줄의 개수와 지금 칸
{
  const { act: _, ...many } = scenes.find((s) => s.name === "패널-여덟칸");
  scenes.push(
    { ...many, name: "패널-남은일", act: async (page) => { await openTab(page, "reviews"); await page.waitForTimeout(300); await openTab(page, "changes"); await page.waitForTimeout(300); } },
    {
      ...many,
      name: "패널-메뉴",
      act: async (page) => {
        await openTab(page, "reviews");
        await page.waitForTimeout(300);
        await openTab(page, "changes");
        await openTab(page, "history");
        await page.locator(".rp .nav [aria-haspopup]").click();
        await page.waitForTimeout(300);
      },
    },
  );
  // 같은 폴더의 대화 셋을 탭으로 연 채 패널을 열어도 지금 탭 이름은 읽혀야 한다
  scenes.push({
    ...many,
    name: "패널-탭셋",
    prefs: { ...many.prefs, tabs: ids.slice(0, 3) },
    list: base.list.map((r) => ({ ...r, folder: base.list[0].folder, folder_name: base.list[0].folder_name })),
    act: async (page) => {
      await openTab(page, "changes");
      await page.waitForTimeout(200);
      const w = await page.locator(".tabs .tab.on").evaluate((e) => e.getBoundingClientRect().width);
      if (w < 139) throw new Error(`지금 탭이 ${w}px 로 줄었어요`);
    },
  });
  // 적던 글과 Esc(이슈 483): Esc 로 글 칸이 먼저 사라져도 패널은 남고, 접었다 열어도 글이 남는다.
  // 키 처리 사이에 화면이 바뀌는 순서는 실제 브라우저에서만 보여 여기서 확인한다
  const write = scenes.find((s) => s.name === "저장기록-쓰기");
  scenes.push({
    ...write,
    name: "패널-적던글",
    act: async (page) => {
      const must = (ok, what) => { if (!ok) throw new Error(what); };
      const panel = page.locator(".rp");
      const note = page.getByLabel("기록 설명");
      await openTab(page, "history");
      await note.fill("가격표 고침");
      await page.getByRole("button", { name: "새 시도" }).click();
      await page.getByLabel("시도 이름").fill("새 메뉴");
      await page.keyboard.press("Escape");
      await page.waitForTimeout(150);
      must(await panel.isVisible(), "글 칸의 Esc 에 패널까지 닫혔어요");
      if (await page.locator(".veil").count()) {
        // 덮개 밖 왼쪽 목록에서 누른 Esc 는 패널이 받지 않는다
        await page.locator("input[type=search], .side input").first().focus();
        await page.keyboard.press("Escape");
        await page.waitForTimeout(100);
        must(await panel.isVisible(), "왼쪽 목록의 Esc 에 패널이 닫혔어요");
        await page.locator(".veil").click({ position: { x: 80, y: 300 } });
      } else await page.getByRole("button", { name: "패널 접기" }).click();
      await page.waitForTimeout(150);
      must(!(await panel.count()), "패널이 닫히지 않았어요");
      await openTab(page, "history");
      await page.waitForTimeout(200);
      must((await note.inputValue()) === "가격표 고침", "접었다 열었더니 적던 글이 사라졌어요");
    },
  });
}

handoffScenes({ scenes, ids, view, thread, in2h });
crossCheckScenes({ scenes, ids, view, thread });

// 영어 화면(이슈 246): 몇 장면을 English 로 한 번 더 찍는다. 대화 내용·파일 이름은 자료라 한국어 그대로다
for (const name of ["설정-화면", "설정-일반", "시작-처음", "대화-표답", "목록-상태", "패널-할일", "패널-여덟칸", "이어받기-바꾸는중", "이어받기-설정-고름", "안전점검-의견다름", "안전점검-설정-고름"]) {
  const base = scenes.find((s) => s.name === name);
  if (base) scenes.push({ ...base, name: `${name}-영어`, prefs: { ...base.prefs, lang: "en" } });
}

scenes.push(...readmeScenes({ base, view }));

export function dataFor(scene) {
  return {
    list: scene.list ?? base.list,
    conversations: { ...base.conversations, ...(scene.conversations ?? {}) },
    prefs: scene.prefs ?? {},
    search: scene.search ?? [],
  };
}
