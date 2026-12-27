// 한도로 멈춘 일을 다른 AI 가 이어받는 화면(이슈 481). 카드 상태마다 한 장면씩 둔다
export const SERVICES = [
  { id: "Claude Code", name: "Claude Code", login: "claude auth login", guide: "https://docs.claude.com/claude-code", company: "Anthropic" },
  { id: "Codex", name: "Codex", login: "codex login", guide: "https://developers.openai.com/codex", company: "OpenAI" },
  { id: "Gemini CLI", name: "Gemini CLI", login: "gemini", guide: "https://github.com/google-gemini/gemini-cli", company: "Google" },
];
const CODEX = { service: "Codex", account: null };
const both = { ready: [CODEX, { service: "Gemini CLI", account: null }], connect: false };
const none = { ready: [], connect: true };
const raw = "Claude AI usage limit reached";

export function handoffScenes({ scenes, ids, view, thread, in2h }) {
  const id = ids[0];
  const card = (more = {}) => view("limit", "한도", JSON.stringify({ service: "Claude Code", resets_at: in2h(), card: "c1", effort: "자동", ...more }));
  const log = (stage, failed = false) => ({ ...view("log", "작업 내역"), log: { stage, model: "기본 모델", seconds: 41, failed, items: [], tokens: 0 } });
  const fault = { cause: "limit", title: "사용량 한도에 걸렸어요", todo: "", raw };
  const plan = (html) => view("plan", "변경 계획", "", { html });
  const midway = (more) => [
    plan("<ul><li>메뉴.md: 겨울 메뉴 세 가지와 소개 글을 넣어요.</li><li>가격표.csv: 새 메뉴 가격을 더해요.</li></ul>"),
    log("설계"), log("구현", true), view("report", "구현", "사용량 한도에 걸렸어요.", { fault }),
    card(more),
    view("summary", "변경 요약", "", { head: "1개를 수정했어요.", changes: [{ tag: "mod", path: "메뉴.md" }], files: [] }),
  ];
  const error = view("error", "요청 확인 실패", `사용량 한도에 걸렸어요.\n\n자세한 내용\n${raw}`);
  const at931 = () => { const d = new Date(); d.setHours(9, 31, 0, 0); return d.getTime() / 1000; };

  /** rest 의 마지막 한도 카드를 이어 할 수 있는 대화 */
  const chat = (rest, more = {}, state = "changed") => {
    const c = thread(...rest);
    const at = c[id].messages.findLastIndex((m) => m.kind === "limit");
    const kind = state === "before" ? "resend" : state === "check" ? "check" : "continue";
    Object.assign(c[id], { can_revert: state === "changed", resume: { card: at, kind, state }, ai: null }, more);
    return c;
  };
  /** 넘겨받은 차례: 앞은 멈춘 차례, 뒤는 새 차례 */
  const taken = (auto, last, more) => chat(
    [...midway(), view("mine", "나", auto ? "Codex 로 이어 하기 (자동)" : "Codex 로 이어 하기", { meta: "Codex, 기본 모델, 자동" }),
      view("handoff", "이어받기", "", { handoff: { kind: "continue", from: "Claude Code", auto, at: at931() } }), ...last],
    { resume: null, can_revert: true, ai: { service: "Codex", account: null, from: "Claude Code", until: in2h() }, ...more });
  const live = (more) => ({ status: "running", stage: "", step: 0, steps: 0, activities: [], note: "", plan: [], started: Math.floor(Date.now() / 1000) - 8, ...more });

  const add = (name, conversations, { targets = both, prefs = {}, act, mocks = {} } = {}) => {
    for (const theme of ["light", "dark"]) {
      scenes.push({
        name: `이어받기-${name}${theme === "dark" ? "-다크" : ""}`,
        prefs: { theme, tabs: [id], ...prefs }, conversations, act,
        mocks: { services: SERVICES, handoff_targets: targets, ...mocks },
      });
    }
  };
  const until = (text) => async (page) => {
    await page.getByText(text).first().waitFor({ timeout: 3000 });
    await page.waitForTimeout(150);
  };
  const ready = until(/다른 AI 로 이어 하면|Continuing with another AI/);
  add("계획전", chat([error, card()], {}, "before"), { act: ready });
  add("바꾸는중", chat(midway()), { act: ready });
  add("점검만남음", chat(midway(), { can_revert: true }, "check"), { act: ready });
  add("되돌린뒤", chat(midway(), {}, "reverted"), { act: ready });
  add("다른AI없음", chat(midway()), { targets: none, act: until("다른 AI 를 연결해 두면") });
  add("예약해둠", chat(midway()), { act: async (page) => { await ready(page); await page.getByRole("button", { name: "풀리면 이어 하기" }).evaluate((b) => b.click()); /* 맥 화면이 잠겨 있어도 눌리게 */ await until("남은 계획을 만들어요")(page); } });
  add("이미풀림", chat(midway({ resets_at: 1000 })), { act: ready });
  add("시각모름", chat(midway({ resets_at: null })), { act: ready });
  add("못넘김", chat(midway({ auto_failed: "used", auto_to: "Codex" })), { targets: { ready: [both.ready[1]], connect: false }, act: ready });
  const codex = (more) => midway({ service: "Codex", ...more });
  add("이어받은AI도한도", chat([...midway(), view("mine", "나", "Codex 로 이어 하기 (자동)", { meta: "Codex, 기본 모델, 자동" }),
    view("handoff", "이어받기", "", { handoff: { kind: "continue", from: "Claude Code", auto: true, at: at931() } }),
    ...codex({ auto_failed: "once", auto_to: "Codex" })], { ai: { service: "Codex", account: null, from: "Claude Code", until: in2h() } }), { targets: { ready: [both.ready[1]], connect: false, resting: [{ service: "Claude Code", at: in2h() }] }, act: until("이어받은 Codex 도") });
  add("보내는중", chat(midway()), { act: async (page) => { await ready(page); await page.getByRole("button", { name: "Codex 로 이어 하기" }).evaluate((b) => b.click()); await until("보내는 중")(page); }, mocks: { handoff: { $never: true } } });
  add("넘기는중", chat(midway(), { resume: null, live: live({ stage: "넘기기", handing: "Codex" }) }), { act: until("Codex 로 넘기는 중이에요.") });
  add("이어받음-누름", taken(false, [view("answer", "답변", "", { html: "<p>가격표.csv 에 새 메뉴 가격까지 넣었어요.</p>" })]), { act: until("이어받았어요") });
  add("이어받음-자동", taken(true, [plan("<ul><li>가격표.csv: 새 메뉴 가격을 더해요.</li></ul>")], { live: live({ status: "waiting", plan: ["구현"] }) }), { act: until("자동으로 이어받았어요") });

  // 설정 › 일반의 '사용량을 다 쓰면'
  const setting = (name, prefs, readiness = "ready") => {
    for (const theme of ["light", "dark"]) {
      scenes.push({
        name: `이어받기-설정-${name}${theme === "dark" ? "-다크" : ""}`,
        prefs: { theme, tabs: ["settings"], ...prefs },
        mocks: { services: SERVICES, readiness },
        act: async (page) => {
          await page.locator("#limit-next").evaluate((e) => e.scrollIntoView({ block: "center" }));
          await page.waitForTimeout(200);
        },
      });
    }
  };
  const off = (...names) => ({ $by: "service", map: Object.fromEntries(names.map((n) => [n, "logged_out"])), else: "ready" });
  setting("기본", {});
  setting("고름", { auto_handoff: "Codex" });
  setting("원래AI가Gemini", { auto_handoff: "Codex", service: "Gemini CLI" });
  setting("연결끊김", { auto_handoff: "Codex" }, off("Codex"));
  setting("연결없음", {}, off("Codex", "Gemini CLI"));
}
