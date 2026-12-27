// 만든 AI 와 다른 AI 가 안전 점검하는 화면(이슈 482). 카드 상태마다 한 장면씩 둔다
import { SERVICES } from "./handoff.mjs";

const PHONE = "손님이 문의 양식에 적은 전화번호가 화면 아래에 보여요. 그대로 두면 다른 방문자도 볼 수 있어요.";
const PRICE = "메뉴 가격 두 곳이 가격표와 달라요. 그대로 두면 손님이 틀린 가격을 봐요.";
const PHOTO = "휴대폰에서 메뉴 사진이 화면 밖으로 나가요. 그대로 두면 사진 오른쪽이 잘려요.";
const ALT = "사진 설명 글이 없어요. 그대로 두면 화면 읽기 프로그램을 쓰는 손님은 메뉴를 알 수 없어요.";
const NO_PHONE = "제가 넣은 것은 손님 번호가 아니라 가게 번호예요. 가게 번호를 보여 달라고 하셔서 그대로 둬도 돼요.";
const NO_ALT = "사진 아래에 메뉴 이름이 이미 있어서 없어도 괜찮아요.";
const yes = (fix) => ({ fix, agree: true, why: "맞아요." });
const no = (fix, why) => ({ fix, agree: false, why });

export function crossCheckScenes({ scenes, ids, view, thread }) {
  const id = ids[0];
  const until = (text) => async (page) => { await page.getByText(text).first().waitFor(); await page.waitForTimeout(250); };
  const log = (stage, more = {}) => view("log", "작업 내역", "", { log: { stage, seconds: 41, tokens: 0, cost: 0, denied: [], failed: false, items: [{ kind: "읽기", detail: "index.html" }], ...more } });
  const live = (more) => ({ status: "running", step: 4, steps: 4, note: "", plan: ["설계", "구현", "유지보수", "보안 검토"], checker: "Codex", started: Math.floor(Date.now() / 1000) - 260, activities: [], ...more });

  /** 만들기까지 끝난 차례. 점검 보고서·의견·변경 요약은 엔진이 남기는 순서대로 둔다 */
  const made = (by, fixes, views, more = {}) => [
    view("mine", "나", "가게 소개 페이지를 만들어 줘. 가게 전화번호도 보이게 해 줘.", { meta: "Claude Code, 기본 모델, 자동" }),
    log("구현"), view("report", "구현", "가게 소개 페이지 index.html 을 만들었어요.", { html: "<p>가게 소개 페이지 index.html 을 만들었어요. 메뉴 사진과 가격, 문의 양식을 넣었어요.</p>" }),
    log("보안 검토", { by }), view("report", "보안 검토", "보고", { html: "<p>입력 검증과 개인정보를 확인했어요.</p>", fixes, ...more }),
    ...(views ? [view("opinion", "점검 의견", "", { opinion: { service: "Claude Code", views } })] : []),
    view("summary", "변경 요약", "", { head: "2개를 새로 만들었어요.", changes: [{ tag: "new", path: "index.html" }, { tag: "new", path: "style.css" }], files: [] }),
  ];
  const codex = { service: "Codex" };
  const instead = (why, note) => ({ service: "Claude Code", instead: { service: "Codex", why, note } });
  const add = (name, rest, { act, conv = {} } = {}) => {
    for (const theme of ["light", "dark"]) {
      const c = thread(...rest);
      c[id].messages = rest.map((m, index) => ({ ...m, index }));
      Object.assign(c[id], { can_revert: !conv.live }, conv);
      scenes.push({
        name: `안전점검-${name}${theme === "dark" ? "-다크" : ""}`,
        prefs: { theme, tabs: [id], check_ai: "Codex" },
        mocks: { services: SERVICES, readiness: "ready" },
        conversations: c,
        act,
      });
    }
  };
  const three = [PHONE, PRICE, PHOTO];
  const split = [no(0, NO_PHONE), yes(1), yes(2)];
  const card = until(/안전 점검 결과|Safety check:/);
  add("의견다름", made(codex, three, split), { act: card });
  add("고른뒤", made(codex, three, split), { act: async (page) => { await card(page); await page.locator(".split .seg input").first().evaluate((b) => b.click()); /* 맥 화면이 잠겨 있어도 눌리게 */ await page.waitForTimeout(150); } });
  add("모두다름", made(codex, [PHONE, ALT], [no(0, NO_PHONE), no(1, NO_ALT)]), { act: card });
  add("의견같음", made(codex, [PRICE, PHOTO], [yes(0), yes(1)]), { act: card });
  add("일부만답함", made(codex, three, split.slice(0, 2)), { act: card });
  add("의견못받음", made(codex, [PRICE, PHOTO]), { act: card });
  add("이상없음", made(codex, [], null, { fixes_none: true }), { act: card });
  add("대신점검", made(instead("used"), [PRICE, PHOTO]), { act: card });
  add("대신점검-연결끊김", made(instead("gone"), []), { act: card });
  add("대신점검-실패", made(instead("failed", "10분 안에 끝내지 못했어요."), [PRICE]), { act: card });
  const next = `검토에서 나온 것을 수정해 줘.\n- ${PRICE}\n- ${PHOTO}\n\n그대로 둘 것:\n- ${PHONE}`;
  add("지난차례", [...made(codex, three, split), view("mine", "나", next, { meta: "Claude Code, 기본 모델, 자동" }), view("answer", "답변", "", { html: "<p>가격과 사진을 고쳤어요.</p>" })], { act: card });
  const reads = [{ kind: "읽기", detail: "index.html", done: true }, { kind: "읽기", detail: "style.css", done: true }, { kind: "읽기", detail: "가격표.csv" }];
  add("점검중", made(codex, []).slice(0, 3), { act: until("안전 점검(Codex)"), conv: { live: live({ stage: "보안 검토", activities: reads }) } });
  add("의견묻는중", made(codex, three).slice(0, 5), { act: until("Claude Code 에게 의견을 묻는 중"), conv: { live: live({ stage: "보안 검토", asking: "Claude Code", activities: reads.slice(0, 1) }) } });
  add("시작전확인", [made(codex, [])[0], view("plan", "변경 계획", "", { html: "<ul><li>index.html: 가게 소개와 메뉴, 문의 양식을 넣어요.</li><li>style.css: 색과 글자 크기를 정해요.</li></ul>" })],
    { act: until("끝나면 Codex 가 안전 점검을 해요."), conv: { live: live({ status: "waiting", stage: "확인 기다림", step: 0, steps: 0 }) } });

  add("믿고맡기기확인", [...made(codex, three, split), view("mine", "나", "제목을 '달빛 카페'로 바꿔 줘.", { meta: "Claude Code, 기본 모델, 자동" }), view("plan", "변경 계획", "", { html: "<ul><li>index.html: 제목을 '달빛 카페'로 바꿔요.</li></ul>" })],
    { act: until("앞 안전 점검에서 Codex 가 말한 것이 있어"), conv: { live: live({ status: "waiting", stage: "확인 기다림", step: 0, steps: 0, wary: "Codex" }) } });

  // 설정 › 일반의 '다 만든 뒤 안전 점검'
  const off = { $by: "service", map: { Codex: "logged_out" }, else: "ready" };
  const setting = (name, prefs, readiness = "ready") => {
    for (const theme of ["light", "dark"]) {
      scenes.push({
        name: `안전점검-설정-${name}${theme === "dark" ? "-다크" : ""}`,
        prefs: { theme, tabs: ["settings"], ...prefs },
        mocks: { services: SERVICES, readiness },
        act: async (page) => {
          await page.locator("#check-ai").evaluate((e) => e.scrollIntoView({ block: "center" }));
          await page.waitForTimeout(200);
        },
      });
    }
  };
  setting("기본", {});
  setting("고름", { check_ai: "Codex" });
  setting("같은AI", { check_ai: "Codex", service: "Codex" });
  setting("연결끊김", { check_ai: "Codex" }, off);
}
