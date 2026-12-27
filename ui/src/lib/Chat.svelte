<script lang="ts">
  // 대화 한 개: 말풍선 목록, 입력창, 오른쪽 패널. 공유·내보내기는 왼쪽 목록 ⋯ 메뉴(2026-12-14 사용자: 위쪽 버튼 줄은 필요 없음).
  // 말풍선 아래 단추(복사·듣기·저장·곁가지·새 대화·고치기·다시 보내기)는 두지 않는다(이슈 299, 2026-12-17 사용자: 단추가 너무 많음).
  import { untrack } from "svelte";
  import { escFree, escStops } from "./escstop";
  import { api, errText, type Conversation, type Linked, svcKind, toInput, type SendMeta, type Target, type View } from "../app";
  import Icon from "./Icon.svelte";
  import LinkHelper from "./LinkHelper.svelte";
  import { tokenLike } from "./linkcards";
  import AiTurn from "./AiTurn.svelte";
  import Examples from "./Examples.svelte";
  import { onFileDrop } from "./filedrop";
  import Composer from "./Composer.svelte";
  import RightPanel from "./RightPanel.svelte";
  import RevertBox from "./RevertBox.svelte";
  import RevertToBox from "./RevertToBox.svelte";
  import ChangesBox from "./ChangesBox.svelte";
  import QueueStrip from "./QueueStrip.svelte";
  import ResendBox from "./ResendBox.svelte";
  import { serviceOf } from "./ServiceIcon.svelte";
  import Thumb from "./Thumb.svelte";
  import { ui } from "./store.svelte";
  import { chatStat, group } from "./turns";
  import { carryOn, limitOf, type Carry } from "./carry";
  import PlanDecide from "./PlanDecide.svelte";
  import Privacy from "./Privacy.svelte";
  import { t, tk } from "../i18n/index.svelte";

  let { id }: { id: string } = $props();

  // 읽기만 폴더(이슈 140): 패널이 접혀 있어도 입력창 위에 늘 알린다. 지침 창을 닫으면 다시 본다
  let locked = $state(false);
  $effect(() => {
    if (ui.guiding) return;
    const at = id;
    api.folderGuide(at)
      .then((v) => at === id && (locked = !!v.guide.readonly))
      .catch(() => (locked = false));
  });
  let conv = $state<Conversation | null>(null);
  let missing = $state(false);
  let thread: HTMLDivElement | undefined = $state();
  let reverting = $state(false);
  /** 앞선 변경 시점으로 되돌릴 요약 자리(이슈 210) */
  let revertingTo = $state<number | null>(null);
  let viewingChanges = $state(false);
  let viewFirst = $state<string>();
  let width = $state(1280);
  let composer: Composer | undefined = $state();
  let stick = true;
  /** 맨 아래까지 따라가는 중(보내기·'최신 메시지로'): 닿거나 사용자가 위로 올릴 때까지 답이 길어져도 계속 붙는다(이슈 303) */
  let chasing = false;
  let lastTop = 0;
  /** 맨 아래에서 꽤 올라가 있다: '최신 메시지로' 단추를 보인다(이슈 303) */
  let away = $state(false);
  /** 올려 보는 동안 아래에 새 답이 왔다 */
  let fresh = $state(false);
  /** 단추를 누른 직후: 내려가는 동안 단추를 그 자리에 둬 연달아 누른 것이 아래 글에 떨어지지 않게 한다 */
  let jumping = $state(false);
  const gap = () => (thread ? thread.scrollHeight - thread.scrollTop - thread.clientHeight : 0);
  /** 단추를 보일지: 새 답이 와 있으면 조금만 올라가 있어도 보인다 */
  function mark() {
    const g = gap();
    if (g < 80) fresh = false;
    away = g > (fresh ? 80 : 240);
  }
  function onScroll() {
    const top = thread?.scrollTop ?? 0;
    // 닿았거나 사용자가 위로 올렸으면 따라가기를 끝낸다(내려가는 중의 스크롤은 끝내지 않는다)
    if (gap() < 80 || top < lastTop - 2) chasing = false;
    lastTop = top;
    mark();
  }
  function chase() {
    stick = true;
    chasing = true;
  }
  function toLatest() {
    chase();
    fresh = false;
    jumping = true;
    setTimeout(() => (jumping = false), 500);
    // 답이 나오는 중에는 바닥이 계속 내려가서 부드럽게 가면 못 닿는다
    if (thread?.scrollTo && !busy) thread.scrollTo({ top: thread.scrollHeight, behavior: "smooth" });
    else if (thread) thread.scrollTop = thread.scrollHeight;
    composer?.focus();
  }
  /** 검색에서 찾아 온 내 요청 자리(잠깐 테두리) */
  let flash = $state<number | null>(null);
  /** 로그인 오류의 '로그인하기': 입력창에서 고른 AI 가 실패한 그 AI 일 때만 입력창 위에서 하고, 다르거나 계정이 여럿이면 설정에서 한다 */
  function login(meta?: string) {
    const failed = serviceOf(meta, ui.prefs.service ?? "Claude Code");
    const now = composer?.picked();
    if (now && svcKind(now) === failed && !ui.accountsOf(now).length) composer?.askLogin();
    else ui.openSettings("general");
  }

  /** 뒤에 바뀐 파일이 있어 되돌릴지 묻는 중인 다시 보내기(실패·중지 뒤 '다시 보내기') */
  let pending = $state<{ index: number; text: string; files: string[]; changes: number; changed: string[] } | null>(null);
  /** 그 자리에 지금 있는 요청 글(엔진이 맞는지 다시 본다) */
  const bodyAt = (index: number) => conv?.messages.find((m) => m.index === index)?.body ?? "";

  const tick = $derived(ui.ticks[id] ?? 0);
  const turns = $derived(conv ? group(conv.messages) : []);
  /** 확인을 기다리는 계획(이슈 431 시안 2.1 B안): 마지막 차례의 마지막 계획을 입력창 위에서 정한다 */
  const pendingPlan = $derived.by(() => {
    if (conv?.live?.status !== "waiting" || !turns.length) return null;
    const tn = turns[turns.length - 1];
    const i = tn.ai.shown.findLastIndex((v) => v.kind === "plan");
    return i >= 0 ? { plan: tn.ai.shown[i], carried: !!tn.ai.handed && tn.ai.handed.kind !== "resend", service: serviceOf(tn.mine?.meta, ui.prefs.service ?? "Claude Code") } : null;
  });
  const stat = $derived(conv ? chatStat(conv) : null);
  // '변경 되돌리기'는 마지막 변경을 되돌리므로 그 변경의 요약 카드에만 붙인다(엔진이 자리를 알려 줌, #211 리뷰).
  // 자리를 주지 않는 예전 자료면 마지막 요약 카드. 앞 카드는 '이 변경 전으로 되돌리기'(이슈 210)
  const revertAt = $derived(
    conv?.last_card !== undefined ? conv.last_card : (conv?.messages.findLast((m) => m.kind === "summary")?.index ?? null),
  );
  const busy = $derived(!!conv?.live);
  /** 아직 아무 말도 없는 대화(이슈 483) */
  const blank = $derived(!!conv && !conv.messages.length && !conv.live);
  const showFiles = $derived(ui.panelShown(width, id));
  /** 이 대화의 마지막 변경 요약('이번 변경' 칸, 이슈 431) */
  const lastChange = $derived(conv?.messages.findLast((m) => m.kind === "summary") ?? null);
  /** 그 변경 뒤에 되돌렸으면 그 결과 글 */
  const undone = $derived(lastChange ? (conv?.messages.findLast((m) => m.kind === "revert" && m.index > lastChange.index)?.body ?? "") : "");
  /** 일부 파일만 되돌렸으면 사본이 남아 엔진이 그 요약을 계속 가리킨다 */
  const undonePart = $derived(!!undone && conv?.last_card === lastChange?.index);
  // 보고 있는 동안 새 변경이 끝나면 오른쪽 '이번 변경' 칸을 연다(시안 2.1 B안). 처음 열 때 있던 요약으로는 열지 않는다.
  // 다시 보내기·판 바꾸기로도 마지막 요약의 자리가 바뀌므로, 일하던 중이었고 자리가 늘었을 때만 새 변경으로 본다
  let seenChange: { id: string; at: number | null; busy: boolean } | null = null;
  $effect(() => {
    if (!conv) return;
    const at = lastChange?.index ?? null;
    const before = seenChange;
    seenChange = { id, at, busy };
    if (!before || before.id !== id) return; // 대화를 처음 연 때
    if (before.busy && at !== null && at > (before.at ?? -1)) {
      ui.openChanges(width, id);
    }
  });

  /** 좁은 창에서 패널이 대화를 덮고 있으면 걷는다: 패널에서 넣은 글·보낸 요청이 바로 보이게(이슈 483) */
  const uncover = () => { if (width < 1100) ui.panelNarrow = false; };

  // 미리보기 창에서 고른 곳을 이 대화 입력칸에 넣는다(이슈 141)
  $effect(() => {
    const p = ui.picked;
    if (!p || p.id !== id || !composer) return;
    ui.picked = null;
    uncover();
    // 여러 곳을 고르면 첫 줄(머리말)은 한 번만 둔다(사용자 리뷰)
    const [head, ...rest] = p.text.split("\n");
    composer.fill(composer.typed().includes(head) ? rest.join("\n") : p.text);
  });

  // 검색에서 연 대화(#120 P1-7): 맞은 글이 든 차례의 내 요청으로 스크롤하고 잠깐 표시한다.
  // 이미 열려 있던 대화여도 찾아갈 자리가 바뀌면 다시 움직인다
  $effect(() => {
    const f = ui.focus;
    if (!f || f.id !== id || !conv) return;
    ui.focus = null;
    stick = false;
    const at = conv.messages.findLast((m) => m.kind === "mine" && m.index <= f.index)?.index ?? f.index;
    setTimeout(() => {
      const el = thread?.querySelector<HTMLElement>(`[data-index="${at}"]`);
      if (!el) return;
      el.scrollIntoView?.({ block: "center" });
      mark();
      flash = at;
      setTimeout(() => (flash = null), 1600);
    });
  });

  /** 보이는 대화를 읽기 시작한 차례(ui.stamp) */
  let shownAt = 0;
  async function load() {
    const want = id;
    const at = ui.stamp();
    try {
      const c = await api.conversation(want);
      if (want !== id || at < shownAt) return; // 나중에 시작한 읽기가 이미 들어왔다
      shownAt = at;
      const l = ui.lives[want];
      // 끝났다는 값은 덧씌우지 않는다: 이 읽기에는 마지막 변경 요약이 없을 수 있다. 아래 effect 가 다시 읽는다
      if (l?.live && l.at > at) c.live = l.live;
      // 새 답: 글이 늘었거나 답이 나오는 중(판 바꾸기·되돌리기로 높이만 달라진 것은 세지 않는다)
      show(c.messages.length > (conv?.messages.length ?? 0) || !!c.live, () => {
        conv = c;
        missing = false;
      });
    } catch {
      if (want === id && at >= shownAt) missing = true;
    }
  }

  /** 맨 아래로. 고를 것이 있는 점검 카드가 칸보다 길면 한쪽 의견만 보이지 않게 카드 머리에 멈춘다(이슈 482) */
  function toEnd(past = false) {
    if (!thread) return;
    thread.scrollTop = thread.scrollHeight;
    const over = past ? 0 : overHead();
    if (over < 0) thread.scrollTop += over;
  }
  /** 고를 카드의 머리가 칸 위로 얼마나 넘어갔는지(0보다 작으면 넘어감) */
  function overHead(): number {
    const card = thread && [...thread.querySelectorAll("[data-head]")].at(-1);
    return card && thread ? card.getBoundingClientRect().top - thread.getBoundingClientRect().top - 12 : 0;
  }

  /** 화면을 바꾸면서 맨 아래에 있었으면 계속 붙인다. more: 새 답이 온 것인지 */
  function show(more: boolean, change: () => void) {
    stick = !thread || chasing || gap() < 80;
    const before = thread?.scrollHeight ?? 0;
    // 버튼을 누르려고 카드를 다 내려 읽었으면 머리로 되돌리지 않는다
    const past = !chasing && overHead() < -4;
    change();
    if (stick && ui.focus?.id !== id) queueMicrotask(() => { toEnd(past); away = false; fresh = false; });
    // 올려 보는 중에 아래가 길어졌으면 새 답이 온 것
    else if (!stick) queueMicrotask(() => { if (more && thread && thread.scrollHeight > before + 8) fresh = true; mark(); });
  }

  // 대화 전체는 내용이 바뀐 때만 읽는다(이슈 421)
  $effect(() => {
    void ui.msgTicks[id];
    void id;
    untrack(load);
  });
  // 진행 알림은 진행 상태만 바꾼다. 일이 끝났으면 마지막 답과 함께 바뀌게 대화를 읽는다
  $effect(() => {
    const l = ui.lives[id];
    if (!l) return;
    untrack(() => {
      if (!conv || conv.id !== id || l.at < shownAt) return;
      if (l.live) show(true, () => (conv!.live = l.live));
      else if (conv.live) load();
    });
  });

  // 끌어다 놓은 파일은 지금 보는 대화의 첨부로(F16)
  $effect(() => onFileDrop((paths) => { if (ui.active === id) composer?.add(paths); }));

  /** 나눈 계획의 일마다 따로 된 작업 공간에 맡긴다(이슈 145): 입력창에서 고른 AI 로 */
  async function split(at: number, parts: { title: string; task: string }[]) {
    const meta = composer?.current();
    if (!meta) return false;
    try {
      const ids = await api.workspaceSplit({ id, at, parts, service: meta.service, model: meta.model, model_label: meta.label, effort: meta.effort });
      await ui.refresh();
      ui.say(t("{n}개로 나눠 맡겼어요. 줄마다 진행을 계획 카드에서 볼 수 있어요.", { n: ids.length }));
      return true;
    } catch (e) {
      ui.say(errText(e), true);
      return false;
    }
  }

  // 대화 하나에서 여러 폴더(이슈 178): 붙인 폴더와 폴더마다 맡기기
  let linked = $state<Linked[]>([]);
  let linkedFor = "";
  $effect(() => {
    if (id === linkedFor) return;
    linkedFor = id;
    linked = [];
    api.foldersGet(id).then((l) => { if (linkedFor === id) linked = l ?? []; }).catch(() => {});
  });

  async function addFolder() {
    const f = await api.pickFolder().catch(() => null);
    if (!f) return;
    try {
      linked = await api.foldersAdd(id, f);
      ui.say(t("폴더를 함께 쓰게 했어요. 다른 폴더의 일을 말하면 AI 가 폴더마다 나눠 맡길 계획을 보여 줘요."));
    } catch (e) {
      ui.say(errText(e), true);
    }
  }

  async function removeFolder(l: Linked) {
    try {
      linked = await api.foldersRemove(id, l.path);
    } catch (e) {
      ui.say(errText(e), true);
    }
  }

  async function route(at: number, parts: { title: string; task: string }[]) {
    const meta = composer?.current();
    if (!meta) return false;
    try {
      const ids = await api.routeSend({ id, at, parts: parts.map((p) => ({ folder: p.title, task: p.task })), service: meta.service, model: meta.model, model_label: meta.label, effort: meta.effort });
      await ui.refresh();
      ui.say(t("폴더 {n}곳에 맡겼어요. 진행은 계획 카드에서 볼 수 있어요.", { n: ids.length }));
      return true;
    } catch (e) {
      ui.say(errText(e), true);
      return false;
    }
  }

  // 대신 조작 중(이슈 148 웹사이트, 256 컴퓨터 앱): 지금 일하는 단계의 마지막 내역이 조작 연결이면 띠로 알리고 멈출 수 있게.
  // 앱은 누르기·입력·키일 때만 '마우스를 쓰지 마세요' 경고, 살펴보기만 할 때는 짧은 안내
  const operating = $derived.by((): "browser" | "desktop" | "desktop-look" | null => {
    const l = conv?.live;
    if (!l || l.status !== "running") return null;
    const last = l.activities[l.activities.length - 1];
    if (!last || last.kind !== "연결") return null; // i18n-ok: 엔진이 보내는 작업 종류와 비교
    if (last.detail.startsWith("browser ")) return "browser";
    if (/^desktop desktop_(press|type|key)\b/.test(last.detail)) return "desktop";
    if (last.detail.startsWith("desktop ")) return "desktop-look";
    return null;
  });

  async function send(text: string, files: string[], meta: SendMeta, revise = false) {
    // 도우미 대화에 토큰을 적어 보내면 AI 서비스로 전송되고 기록에도 남는다: 보내지 않고 입력창·초안을 비운 뒤 연결 칸으로 안내한다(이슈 348).
    // 엔진(send_with)도 같은 검사로 막는다. 여기는 초안까지 지우는 빠른 안내다
    if (conv?.helper && tokenLike(text)) {
      composer?.wipe();
      ui.say(t("토큰이 보여서 보내지 않고 입력창을 비웠어요. 토큰은 입력창 위 연결 칸에 넣어 주세요."), true);
      return false;
    }
    // 새 요청을 보내면 한도 예약은 지운다. 남겨 두면 나중에 옛 요청이 다시 가며 지금 대화를 앞 판으로 밀어낸다
    ui.cancelResume(id, true);
    try {
      const how = await api.send({ ...toInput(id, text, files, meta), revise: revise || undefined });
      if (how === "now") chase();
      return how ?? "now";
    } catch (e) {
      ui.say(errText(e), true);
      return false;
    }
  }

  // 보기 단추(#120 P1-3): 고른 말을 입력창의 서비스·모델로 그대로 보낸다. 입력창 초안·첨부는 둔다
  let choosing = $state(false);
  let decide = $state<ReturnType<typeof PlanDecide>>();
  // 오른쪽 패널의 'AI 에게 맡기기'(이슈 154): 이 대화 입력창에 글을 넣는다
  $effect(() => {
    const f = ui.filling;
    if (f && f.id === id && composer) {
      ui.filling = null;
      uncover();
      composer.fill(f.text);
    }
  });

  // 할 일 '시작'(이슈 328): 진행 상황 칸에서 시작한 할 일을 입력창의 서비스·모델로 바로 보낸다.
  // 일하는 중이면 다음 요청으로 맡겨진다. 입력창 초안·첨부는 둔다
  $effect(() => {
    const s = ui.starting;
    if (!s || s.id !== id || !composer) return; // 입력창이 준비되면 받는다
    ui.starting = null;
    uncover();
    untrack(() => void startTodo(s.item, s.text).then(s.done, () => s.done(false)));
  });
  /** 보냈으면 true. 못 보냈으면 진행 상황 칸이 할 일을 '하는 중'으로 옮기지 않는다(이슈 338) */
  async function startTodo(item: string, text: string): Promise<boolean> {
    if (choosing) {
      ui.say(t("지금은 보낼 수 없어요. 잠시 뒤 다시 눌러 주세요."), true);
      return false;
    }
    const meta = composer?.current(); // 설치·로그인이 안 됐으면 입력창이 이유를 알린다
    if (!meta) return false;
    choosing = true;
    try {
      // plain: 할 일 글의 머리말로 조사 모드(웹 검색)가 켜지지 않게 한다. AI 가 제안한 글일 수 있다
      const how = await send(text, [], { ...meta, plain: true });
      // 바로 시작했을 때만 '맡겼어요'로 본다. 차례를 기다리는 요청은 아직 시작하지 않았다
      if (how === "now") ui.started[id] = { item, ran: false };
      return !!how;
    } finally {
      choosing = false;
    }
  }

  // Esc 로 멈추기(이슈 326): 지금 보는 대화가 일하는 중일 때만(조건은 escstop.ts)
  // 창·메뉴는 Esc 를 받자마자 사라지므로, 달리 쓸 곳이 있었는지는 키 입력이 시작될 때 적어 둔다(이슈 338)
  let escFreeAtStart = false;
  $effect(() => {
    const note = (e: KeyboardEvent) => { if (e.key === "Escape") escFreeAtStart = escFree(e); };
    window.addEventListener("keydown", note, true);
    return () => window.removeEventListener("keydown", note, true);
  });
  function escStop(e: KeyboardEvent) {
    if (!escFreeAtStart || !escStops(e, busy, id === ui.active)) return;
    e.preventDefault();
    void api.stop(id);
  }

  // 요약하고 이어가기(이슈 131): 엔진이 정한 요약 요청을 읽기만으로 보내고, 그 요약부터 맥락으로 쓴다
  async function summarize() {
    const meta = composer?.current();
    if (!meta || busy || choosing) return;
    choosing = true;
    try {
      ui.cancelResume(id, true);
      const how = await api.send({ id, text: "", service: meta.service, model: meta.model, model_label: meta.label, effort: meta.effort, files: [], summary: true, account: meta.account });
      if (how === "now") chase();
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      choosing = false;
    }
  }

  async function choose(text: string) {
    const meta = composer?.current();
    if (!meta || busy || choosing) return false; // 두 번 빨리 눌러도 한 번만 보낸다
    choosing = true;
    try {
      return !!(await send(text, [], meta)); // 못 보냈으면 '직접 쓰기'에 적은 글을 남긴다
    } finally {
      choosing = false;
    }
  }

  // 연결 칸의 확인 결과(이슈 348)를 입력창의 서비스·모델로 보낸다. AI 가 답하는 중이면 다음 요청으로 맡겨진다
  async function report(text: string) {
    const meta = composer?.current();
    if (meta) await send(text, [], meta);
  }

  // 다시 보내기(#129, 실패·중지·한도 카드에서): 그 요청과 뒤 기록은 이전 판으로 남는다.
  // 그 요청 뒤에 파일을 바꿨으면 먼저 알리고 묻는다(되돌리기는 가장 최근 변경만 됨)
  function resend(index: number, text: string, files: string[]) {
    if (busy || !conv) return;
    const after = conv.messages.filter((m) => m.index > index);
    const sums = after.filter((m) => m.kind === "summary");
    if (sums.length) {
      const changed = (sums.at(-1)?.files ?? []).map((f) => f.name);
      pending = { index, text, files, changes: sums.length, changed };
    } else void go(index, text, files, false);
  }

  async function go(index: number, text: string, files: string[], revertFirst: boolean) {
    const meta = composer?.current();
    if (!meta) return false;
    ui.cancelResume(id, true);
    try {
      if (revertFirst) ui.say(await api.revert(id, null));
      await api.send({ id, text, service: meta.service, model: meta.model, model_label: meta.label, effort: meta.effort, account: meta.account, files, rewind: index, rewind_body: bodyAt(index) });
      chase();
      if (!revertFirst) ui.say(t("앞 답은 요청 아래 ‹ › 로 다시 볼 수 있어요."));
      return true;
    } catch (e) {
      ui.say(errText(e), true);
      return false;
    }
  }

  /** 이 대화에서만 쓰는 AI(이슈 481). 원래 AI 가 풀리는 시각이 지나면 원래대로 돌아간다 */
  /** 도는 중이지만 파일은 바뀌지 않는 때(계획 확인·넘기는 중). 바뀐 내용은 계속 볼 수 있다 */
  const still = $derived(conv?.live?.status === "waiting" || !!conv?.live?.handing);
  const chatAi = $derived(conv?.ai && (busy || conv.ai.until === null || conv.ai.until > ui.now) ? conv.ai : null);
  /** 입력창에서 AI 를 직접 골랐다: 이 대화에만 쓰던 것을 지우고 앱 전체 선택을 따른다 */
  function dropAi() {
    if (!conv?.ai) return;
    conv.ai = null;
    api.chatAiClear(id).catch((e) => ui.say(errText(e), true));
  }

  /** 한도로 멈춘 일을 무엇으로 이을지. to 가 없으면 멈춘 AI 로, later 면 풀리는 그 계정으로 */
  function carryJob(card: View, to?: Target, later = false): Carry | null {
    const lim = limitOf(card);
    const job: Carry = {
      card: card.index, key: lim.key, service: to?.service ?? lim.service, account: to ? to.account : later ? (lim.account ?? "") : null,
      model: null, label: "기본 모델", effort: lim.effort || (ui.prefs.effort ?? "자동"), // i18n-ok: 엔진에 저장하는 값
    };
    if (to || composer?.picked() !== job.service) return job;
    // 멈춘 AI 를 입력창에서 고른 채면 거기서 고른 모델·생각할 시간을 쓴다
    const meta = composer.current();
    if (!meta) return null; // 설치·로그인이 안 됐으면 입력창이 까닭을 알린다
    const same = !later || lim.account === composer.pickedAccount();
    return { ...job, account: later ? job.account : (meta.account ?? null), effort: meta.effort, ...(same ? { model: meta.model, label: meta.label } : {}) };
  }
  async function carry(card: View, to?: Target): Promise<void> {
    const job = conv && !busy ? carryJob(card, to) : null;
    if (!conv || !job) return;
    const resend = conv.resume?.kind === "resend";
    try {
      if (!(await carryOn(conv, job))) {
        ui.say(t("그사이 대화가 바뀌었어요. 다시 확인해 주세요."), true);
        return;
      }
      ui.cancelResume(id, true);
      chase();
      if (resend) ui.say(t("앞 답은 요청 아래 ‹ › 로 다시 볼 수 있어요."));
      await load();
    } catch (e) {
      ui.say(errText(e), true);
    }
  }
  function carryLater(card: View, at: number) {
    const job = carryJob(card, undefined, true);
    if (job) ui.resumeAt(id, at, job);
  }

  function pick(choice: "revert" | "keep" | null) {
    const p = pending;
    pending = null;
    if (p && choice) void go(p.index, p.text, p.files, choice === "revert");
  }

  async function switchTo(index: number, k: number) {
    // 판을 바꾸면 자리가 달라지므로 한도 예약은 지운다(엉뚱한 요청을 다시 보내지 않게)
    ui.cancelResume(id, true);
    try {
      await api.switchVersion(id, index, k);
    } catch (e) {
      ui.say(errText(e), true);
    }
  }

  async function chooseFolder() {
    const f = await api.pickFolder().catch(() => null);
    if (f) ui.startIn(f);
  }
</script>

<svelte:window bind:innerWidth={width} onkeydown={escStop} />

{#if missing}
  <div class="gone"><p>{t("이 대화를 찾지 못했어요. 목록에서 지워졌을 수 있어요.")}</p></div>
{:else if conv}
  <div class="body">
    <div class="center" class:blank>
      {#if !conv.folder_ok}
        <div class="warn" role="alert">
          {t("폴더를 찾지 못했어요. 옮겼거나 지웠다면 폴더를 다시 골라 새 대화를 시작해 주세요.")}
          <button class="link" type="button" onclick={chooseFolder}>{t("폴더 고르기")}</button>
        </div>
      {/if}
      {#if conv.workspace}
        <!-- 따로 된 작업 공간(이슈 144): 원래 폴더가 아니라는 것과 넣는 길을 늘 보이게 -->
        <div class="space" role="note">
          <span>{t("따로 된 작업 공간이에요({label}). 여기서 바뀐 것은 원래 폴더 '{origin}'에 아직 들어가지 않았어요.", { label: conv.workspace.label, origin: conv.workspace.origin_name })}</span>
          <button class="link" type="button" onclick={() => (ui.merging = { id })}>{t("원래 폴더에 넣기")}</button>
        </div>
      {/if}
      {#if linked.length}
        <!-- 함께 쓰는 폴더(이슈 178): 지금 어느 폴더들이 연결돼 있는지 늘 보이게 -->
        <div class="linked" role="group" aria-label={t("함께 쓰는 폴더")}>
          <span class="lab">{t("함께 쓰는 폴더")}</span>
          {#each linked as l (l.path)}
            <span class="chip" title={l.path}>{l.name}<button type="button" aria-label={t("{name} 폴더 연결 해제", { name: l.name })} title={t("연결 해제(폴더 안 파일은 그대로)")} onclick={() => removeFolder(l)}>×</button></span>
          {/each}
          <button class="link" type="button" onclick={addFolder}>{t("＋ 폴더 추가")}</button>
        </div>
      {/if}
      {#if operating}
        <div class="space browsing" role="status">
          <span>{operating === "desktop"
            ? t("AI 가 허용한 앱을 조작 중이에요. 그동안 마우스·키보드를 쓰시면 엉뚱한 곳이 눌릴 수 있어요.")
            : operating === "desktop-look"
              ? t("AI 가 허용한 앱의 창을 살펴보는 중이에요.")
              : t("AI 가 허용한 사이트에서 브라우저를 조작 중이에요.")}</span>
          <button class="link" type="button" onclick={() => api.stop(id)}>{t("조작 멈추기")}</button>
        </div>
      {/if}
      {#if ui.lanLinks[id]}
        <!-- 같은 와이파이로 보여 주는 중(이슈 142): 켜 둔 것을 잊지 않게 늘 보이고 바로 끌 수 있게 -->
        <div class="space" role="status">
          <span>{t("같은 와이파이에 이 폴더를 보여 주는 중이에요.")}</span>
          <button class="link" type="button" onclick={() => (ui.lanning = id)}>{t("링크 보기")}</button>
          <button class="link" type="button" onclick={() => api.lanStop(id).then(() => { const n = { ...ui.lanLinks }; delete n[id]; ui.lanLinks = n; }).catch((e) => ui.say(errText(e), true))}>{t("끄기")}</button>
        </div>
      {/if}
      {#if conv.secret}
        <!-- 기록을 남기지 않는 대화(이슈 136): 무엇이 다른지 늘 보이게 -->
        <div class="secret" role="note">{t("기록을 남기지 않는 대화예요. 기억에도 쓰지 않고, 탭을 닫거나 앱을 끄면 사라져요.")}</div>
      {/if}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="thread" bind:this={thread} onscroll={onScroll}>
        {#if blank}
          <div class="hello">
            <h1>{t("무엇을 해 볼까요?")}</h1>
            <p>{ui.prefs.confirm === "trust"
              ? t("'{folder}'에서 일해요. 파일은 바로 바꾸고, 끝난 뒤 되돌릴 수 있어요.", { folder: conv.folder_name })
              : t("'{folder}'에서 일해요. 바꾸기 전에 계획을 먼저 보여 드려요.", { folder: conv.folder_name })}</p>
          </div>
        {/if}
        {#each turns as tn, i}
          {#if tn.mine}
            {@const m = tn.mine}
            <div class="mine" class:flash={flash === m.index} data-index={m.index}>
              <div class="b">{m.body}</div>
              {#if m.files.length}
                {@const unread = m.files.filter((f) => f.read === false && !f.unreadable)}
                <div class="thumbs">
                  {#each m.files as f, k}
                    {@const tag = f.unreadable ? t("못 읽는 형식") : f.read === undefined ? "" : f.read ? t("읽음") : t("안 읽음")}
                    <div class="att">
                      <Thumb {id} file={f} size={88} describedby={tag ? `rd-${m.index}-${k}` : undefined} />
                      {#if tag}<span id="rd-{m.index}-{k}" class="read" class:no={f.read === false} class:bad={f.unreadable}>{tag}</span>{/if}
                    </div>
                  {/each}
                </div>
                {#if m.files.some((f) => f.unreadable)}
                  <p class="ehint rhint">{t("AI 가 못 읽는 형식이 있어요. PDF 나 docx 로 저장해 다시 첨부해 주세요.")}</p>
                {/if}
                {#if unread.length}
                  <p class="ehint rhint">{t("안 읽은 첨부가 있어요. 그 파일도 보고 답하게 하려면 '{name}도 읽어 줘'라고 보내 주세요.", { name: unread[0].name })}</p>
                {/if}
              {/if}
              {#if m.versions > 1}
                <div class="macts small">
                  <span class="ver" title={t("판을 바꿔도 폴더 파일은 그대로예요.")}>
                    <button type="button" class="arrow" aria-label={t("앞 답 보기")} disabled={busy || m.at === 0}
                      onclick={() => switchTo(m.index, m.at - 1)}>‹</button>
                    <span aria-label={t("보낸 답 {n}개 중 {k}번째", { n: m.versions, k: m.at + 1 })}>{m.at + 1}/{m.versions}</span>
                    <button type="button" class="arrow" aria-label={t("다음 답 보기")} disabled={busy || m.at === m.versions - 1}
                      onclick={() => switchTo(m.index, m.at + 1)}>›</button>
                  </span>
                </div>
                {#if m.at < m.versions - 1}
                  <p class="ehint">{t("앞 답을 보고 있어요. 폴더 파일은 가장 최근 상태 그대로예요.")}</p>
                {/if}
              {/if}
            </div>
          {/if}
          <AiTurn {id} turn={tn.ai} live={i === turns.length - 1 ? conv.live : null} last={i === turns.length - 1}
            canRevert={conv.can_revert && (!busy || still)} locked={busy} ai={chatAi} {revertAt} onrevert={() => (reverting = true)} onchanges={(p) => ((viewFirst = p), (viewingChanges = true))}
            earlier={busy ? [] : (conv.earlier ?? [])} onrevertto={(msg: number) => (revertingTo = msg)}
            onlogin={() => login(tn.mine?.meta)} onresend={tn.mine && !busy ? () => tn.mine && resend(tn.mine.index, tn.mine.body, tn.mine.files.map((f) => f.path)) : undefined}
            resume={conv.resume} oncarry={busy ? undefined : carry} onlater={carryLater} onsize={(change) => show(false, change)}
            onpick={busy || choosing ? undefined : choose}
            onsplit={busy || conv.workspace ? undefined : split}
            onroute={busy || conv.workspace ? undefined : route}
            space={!!conv.workspace} next={turns[i + 1]?.mine?.body}
            service={serviceOf(tn.mine?.meta, ui.prefs.service ?? "Claude Code")} />
        {/each}
      </div>
      <!-- 대화 글 맨 아래에 겹쳐 띄운다. 입력창 위 안내 띠보다 앞에 둬 띠를 덮지 않는다 -->
      {#if away || jumping}
        <div class="jump">
          <button type="button" class:fresh onclick={toLatest}><Icon name="down" size={14} />{fresh ? t("새 답 보기") : t("최신 메시지로")}</button>
        </div>
      {/if}
      {#if locked}
        <div class="locked" role="note">
          <span>{t("이 폴더는 읽기만 해요. AI 가 답만 하고 파일은 바꾸지 않아요.")}</span>
          <button class="link" type="button" onclick={() => (ui.guiding = id)}>{t("폴더 지침")}</button>
        </div>
      {/if}
      {#if (conv.length ?? 0) > 0 && !busy}
        <div class="long" class:over={conv.length === 2} role="note">
          <span>{conv.length === 2
            ? t("대화가 길어서 AI 가 앞부분을 못 보고 있어요. 요약하고 이어가면 지금까지 정한 것을 놓치지 않아요.")
            : t("대화가 길어지고 있어요. 더 길어지면 AI 가 앞부분을 못 봐요.")}</span>
          <button class="btn" type="button" disabled={choosing} title={t("지금까지 대화를 요약받고, 그 요약부터 이어서 일해요. 파일은 바꾸지 않아요.")}
            onclick={summarize}>{t("요약하고 이어가기")}</button>
        </div>
      {/if}
      {#if conv.helper}<LinkHelper name={conv.helper} {busy} service={composer?.picked()} onreport={report} />{/if}
      {#if conv.queued?.items.length}<QueueStrip {id} queued={conv.queued} {busy} onedit={(text, f) => composer?.restore(text, f)} />{/if}
      {#if pendingPlan && conv.live}
        {#key pendingPlan.plan.index}
          <PlanDecide bind:this={decide} {id} plan={pendingPlan.plan} live={conv.live} folderName={conv.folder_name} service={pendingPlan.service} carried={pendingPlan.carried} onwrite={() => composer?.focus()} />
        {/key}
      {/if}
      <Composer bind:this={composer} {id} {busy} own={chatAi} onadopt={dropAi} waiting={!!pendingPlan} onback={() => decide?.focus()} draft={conv.draft} attaching={conv.attaching} space={!!conv.workspace || !!conv.helper} queued={conv.queued?.items.length ?? 0}
        onsend={(text, files, meta) => send(text, files, meta, !!pendingPlan)} onstop={() => api.stop(id)} onfolder={conv.workspace || conv.helper ? undefined : addFolder} />
      {#if blank && !conv.helper}<div class="ex"><Examples onpick={(text) => composer?.fill(text)} /></div>{/if}
      {#if !conv.messages.length}<Privacy secret={!!conv.secret} />{/if}
    </div>
    {#if showFiles}
      <RightPanel {id} marks={conv.marks} {tick} {stat} last={lastChange} {undone} {undonePart} waiting={!!pendingPlan}
        canRevert={!!conv.can_revert && !busy && !!lastChange && lastChange.index === revertAt}
        onchanges={() => ((viewFirst = undefined), (viewingChanges = true))} onrevert={() => (reverting = true)} onsummary={busy || choosing ? undefined : () => { uncover(); summarize(); }} overlay={width < 1100} onclose={() => ui.setPanel(width, false, id)} />
    {/if}
  </div>
  {#if reverting}<RevertBox {id} onclose={() => (reverting = false)} />{/if}
  {#if revertingTo !== null}<RevertToBox {id} msg={revertingTo} onclose={() => (revertingTo = null)} />{/if}
  {#if viewingChanges}<ChangesBox {id} first={viewFirst} page={lastChange?.files.find((f) => f.page)?.path} onclose={() => (viewingChanges = false)} onrevert={busy ? undefined : () => ((viewingChanges = false), (reverting = true))} />{/if}
  {#if pending}<ResendBox changes={pending.changes} files={pending.changed} canRevert={!!conv.can_revert} onpick={pick} />{/if}
{/if}

<style>
  .body { flex: 1; display: flex; min-height: 0; }
  /* 큰 화면에서 대화·입력창이 한쪽에 쏠리지 않게 가운데 기둥(최대 880px)에 둔다(이슈 389).
     --gutter 는 좌우 여백: 좁으면 28px, 넓으면 남는 폭의 반. 아래 칸과 입력창·알림 줄이 함께 쓴다 */
  .center { flex: 1; display: flex; flex-direction: column; min-width: 0; --wide: calc((100% - 880px) / 2); --gutter: max(28px, var(--wide)); }
  .locked { margin: 0 var(--gutter, 28px) 6px; display: flex; gap: 8px; align-items: baseline; flex-wrap: wrap; font-size: var(--fs-small); color: var(--text-2); }
  .warn { margin: 12px var(--gutter, 28px) 8px; padding: 8px 12px; border: 1px solid var(--danger); border-radius: var(--r-md); color: var(--danger); font-size: var(--fs-small); }
  /* 대화창은 스크롤 막대를 보이지 않는다(이슈 303). 위치는 '최신 메시지로' 단추가 알려 준다 */
  .thread { position: relative; flex: 1; overflow-y: auto; padding: 20px var(--gutter, 28px) 16px; display: flex; flex-direction: column; gap: 16px; min-height: 0; scrollbar-width: none; }
  .thread::-webkit-scrollbar { display: none; }
  .jump { position: relative; height: 0; flex: none; z-index: 2; }
  .jump button {
    position: absolute; bottom: 10px; left: 50%; transform: translateX(-50%); display: inline-flex; align-items: center; gap: 6px;
    padding: 6px 12px; border: 1px solid var(--border-strong); border-radius: 999px; background: var(--surface); color: var(--text-1);
    font-size: var(--fs-small); cursor: pointer; white-space: nowrap;
  }
  .jump button:hover { background: var(--surface-hover); }
  .jump button.fresh { background: var(--primary); border-color: var(--primary); color: var(--text-on-primary); }
  /* 빈 대화(이슈 483): 새 대화 화면처럼 입력창을 가운데에. 대화가 시작되면 아래로 내려간다 */
  .center.blank { overflow-y: auto; --wide: calc((100% - 680px) / 2); }
  .blank .thread { flex: 0 0 auto; margin-top: auto; padding-bottom: 20px; overflow: visible; }
  .blank .ex { margin: 10px var(--gutter) 0; }
  .center.blank > :global(.privacy) { margin-bottom: auto; }
  .hello { text-align: center; color: var(--text-2); word-break: keep-all; }
  .hello h1 { margin: 0; font-size: var(--fs-title); line-height: 1.3; letter-spacing: -.02em; color: var(--text-1); text-wrap: balance; }
  .hello p { margin: 6px 0 0; text-wrap: pretty; overflow-wrap: anywhere; }
  .mine { align-self: flex-end; max-width: 560px; display: flex; flex-direction: column; align-items: flex-end; gap: 4px; }
  .mine .b {
    background: var(--bubble); border-radius: var(--r-xl) var(--r-xl) var(--r-xs) var(--r-xl); padding: 10px 14px;
    white-space: pre-wrap; overflow-wrap: anywhere;
  }
  .thumbs { display: flex; gap: 6px; flex-wrap: wrap; justify-content: flex-end; }
  .att { display: grid; justify-items: center; gap: 4px; }
  .read { font-size: var(--fs-tiny); color: var(--success-text); }
  .read.no { color: var(--text-2); }
  .read.bad { color: var(--danger-text); }
  .macts { display: flex; gap: 8px; align-items: center; justify-content: flex-end; flex-wrap: wrap; }
  .macts.small { gap: 12px; min-height: 20px; }
  .ver { display: inline-flex; align-items: center; gap: 2px; color: var(--text-3); font-size: var(--fs-small); font-variant-numeric: tabular-nums; }
  .arrow { border: 0; background: none; color: var(--text-2); cursor: pointer; font-size: var(--fs-section); padding: 0 6px; line-height: 1; }
  .arrow:disabled { color: var(--text-3); cursor: default; }
  .ehint { margin: 0; font-size: var(--fs-tiny); color: var(--text-3); text-align: right; word-break: keep-all; }
  /* 첨부 안내는 썸네일 아래 상태 글과 떨어뜨리고(간격 sm), 할 일을 알리니 한 단계 진하게 */
  .rhint { margin-top: 4px; color: var(--text-2); }
  .gone { margin: auto; color: var(--text-2); }
  .long { margin: 0 var(--gutter, 28px) 8px; padding: 8px 12px; border: 1px solid var(--border); border-radius: var(--r-md); display: flex; flex-wrap: wrap; gap: 6px 12px; align-items: center; justify-content: space-between; font-size: var(--fs-small); color: var(--text-2); word-break: keep-all; text-wrap: pretty; }
  .long.over { border-color: transparent; background: var(--accent-soft); color: var(--accent-text); }
  .long span { flex: 1 1 16em; }
  .space { margin: 10px max(16px, var(--wide, 0px)) 0; padding: 8px 12px; border-radius: var(--r-md); background: var(--surface-hover); color: var(--text-1); font-size: var(--fs-small); word-break: keep-all; text-wrap: pretty; display: flex; gap: 8px; align-items: baseline; flex-wrap: wrap; }
  .space span { flex: 1; min-width: 14em; }
  .linked { margin: 10px max(16px, var(--wide, 0px)) 0; display: flex; gap: 6px; align-items: center; flex-wrap: wrap; font-size: var(--fs-small); word-break: keep-all; }
  .linked .lab { color: var(--text-3); }
  .linked .chip { display: inline-flex; gap: 4px; align-items: center; padding: 2px 4px 2px 9px; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--surface); overflow-wrap: anywhere; }
  .linked .chip button { background: none; border: 0; padding: 0 4px; color: var(--text-3); cursor: pointer; font-size: var(--fs-small); }
  .secret { margin: 10px max(16px, var(--wide, 0px)) 0; padding: 8px 12px; border-radius: var(--r-md); background: var(--surface-hover); color: var(--text-2); font-size: var(--fs-small); word-break: keep-all; text-wrap: pretty; }
  .mine.flash .b { outline: 2px solid var(--focus); outline-offset: 2px; transition: outline-color .3s; }
</style>
