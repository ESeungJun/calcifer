<script lang="ts" module>
  // 폰·에뮬레이터가 잡혔는지(이슈 401). 패널은 대화마다 새로 만들어지니 30초 동안은 받아 둔 답을 쓴다
  let phoneSeen: { at: number; has: boolean } | null = null;
  /** 시험에서 받아 둔 답을 지운다 */
  export function forgetPhones() {
    phoneSeen = null;
  }
</script>

<script lang="ts">
  // 오른쪽 패널(이슈 111): 위쪽 이름 줄로 칸을 바꾼다. 변경·파일·할 일은 늘 보이고, 나머지(저장 기록, 검토 요청, 실행, 대화 상태, 폰 화면)는 네 번째 자리에서 고른다(이슈 483). 칸마다 제목 줄과 아이콘 버튼.
  // 패널은 대화마다 새로 만들어진다(App 의 {#key}). 저장 기록은 대화 내용이 바뀔 때(msgTicks)만 다시 읽고(활동마다 읽지 않음),
  // 읽는 중에 또 오면 끝난 뒤 한 번만 더 읽는다. 검토 요청은 네트워크를 쓰니 받아 둔 것을 1분 동안 쓴다(ui.prsCache).
  import { tick as flush, untrack } from "svelte";
  import { api, errText, type GitSummary, type Prs, type RunPanel as RunInfo } from "../app";
  import FilePanel from "./FilePanel.svelte";
  import GitHistory from "./GitHistory.svelte";
  import GitReviews from "./GitReviews.svelte";
  import ProgressPanel from "./ProgressPanel.svelte";
  import StatusPanel from "./StatusPanel.svelte";
  import type { ChatStat } from "./turns";
  import RunPanel from "./RunPanel.svelte";
  import PhonePanel from "./PhonePanel.svelte";
  import ChangePanel from "./ChangePanel.svelte";
  import type { View as Msg } from "../app";
  import Caret from "./Caret.svelte";
  import { modal } from "./modal";
  import Icon, { type IconName } from "./Icon.svelte";
  import { ui } from "./store.svelte";
  import { t, tk } from "../i18n/index.svelte";

  let { id, marks, tick, stat = null, onsummary, onclose, overlay = false, last = null, undone = "", undonePart = false, waiting = false, canRevert = false, onchanges, onrevert }: {
    id: string; marks: [string[], string[]]; tick: number;
    /** '이번 변경' 칸(이슈 431): 마지막 변경 요약, 확인 대기 여부, 되돌리기 */
    last?: Msg | null; undone?: string; undonePart?: boolean; waiting?: boolean; canRevert?: boolean; onchanges?: () => void; onrevert?: () => void;
    /** 대화 상태 칸에 보일 값(이슈 300). 대화 화면이 읽은 것 */
    stat?: ChatStat | null;
    /** '요약하고 이어가기'(이슈 131). 일하는 중이면 없음 */
    onsummary?: () => void;
    onclose: () => void; overlay?: boolean;
  } = $props();

  // 이 폴더에 지침이 있는지(아이콘 점, 이슈 137). 창을 닫으면 다시 본다
  let guided = $state(false);
  let locked = $state(false);
  $effect(() => {
    if (ui.guiding) return;
    const at = id;
    api.folderGuide(at)
      .then((v) => {
        if (at !== id) return;
        guided = !!v.preview || v.guide.own_memory;
        locked = !!v.guide.readonly;
      })
      .catch(() => (guided = locked = false));
  });

  type View = "changes" | "files" | "progress" | "status" | "history" | "reviews" | "run" | "phone";
  // 앱 이름이 Moru 이던 때 저장한 키도 읽는다(#183)
  const KEY = "calcifer.panel";
  const saved = localStorage.getItem(KEY) ?? localStorage.getItem("moru.panel");
  let view = $state<View>(saved === "files" || saved === "progress" || saved === "status" || saved === "history" || saved === "reviews" || saved === "run" || saved === "phone" ? saved : "changes");
  let summary = $state<GitSummary | null>(null);
  let prs = $state<Prs | null>(null);
  let tablist: HTMLElement | undefined = $state();
  let fileTick = $state(0);
  let runTick = $state(0);
  let progressTick = $state(0);
  let summaryError = $state<string | null>(null);
  let loading = $state(false);

  /** 늘 이름으로 보이는 칸 셋(이슈 483). 나머지는 네 번째 자리에서 고른다 */
  const MAIN: { id: View; name: string }[] = [
    { id: "changes", name: tk("변경") },
    { id: "files", name: tk("파일") },
    { id: "progress", name: tk("할 일") },
  ];
  const REST: { id: View; icon: IconName; name: string; what: string }[] = [
    { id: "history", icon: "commit", name: tk("저장 기록"), what: tk("지금 상태를 남기고 되돌아가기(커밋)") },
    { id: "reviews", icon: "pr", name: tk("검토 요청"), what: tk("합치기 전에 다른 사람에게 확인받기(PR)") },
    { id: "run", icon: "terminal", name: tk("실행"), what: tk("만든 것을 켜 보는 버튼과 명령 창") },
    { id: "phone", icon: "phone", name: tk("폰 화면"), what: tk("연결한 폰이나 에뮬레이터 보기") },
    { id: "status", icon: "usage", name: tk("대화 상태"), what: tk("AI 가 기억하는 양과 쓴 양") },
  ];
  const TITLE: Record<View, string> = { changes: tk("이번 변경"), files: "", progress: tk("할 일"), status: tk("대화 상태"), history: tk("저장 기록"), reviews: tk("검토 요청"), run: tk("실행"), phone: tk("폰 화면") };

  // 이 폴더에 필요한 칸인지(이슈 401). 네 번째 자리에서 고를 때 필요한 것을 위에 둔다.
  // null 은 아직 모름: 열려 있던 칸을 닫지 않는다
  let runInfo = $state<RunInfo | null>(null);
  let phones = $state<boolean | null>(phoneSeen && Date.now() - phoneSeen.at < 30_000 ? phoneSeen.has : null);
  function need(v: View): boolean | null {
    if (v === "history") return summary ? summary.state !== "not_repo" && summary.state !== "no_git" : null;
    if (v === "reviews") return summary ? !!summary.web || !!prs?.items?.length : null;
    if (v === "run") return runInfo ? runInfo.buttons.length > 0 || runInfo.suggested.length > 0 || runInfo.needs_prep || runInfo.status.running : null;
    if (v === "phone") return phones;
    return true;
  }
  /** 직접 고른 칸. 이 폴더에 필요 없어 보여도 이 대화에서는 둔다 */
  let opened = $state<View | null>(null);
  // 대화 상태는 어느 폴더에나 맞아 위로 올리지 않고 늘 맨 아래에 둔다
  const order = (v: View) => (v === "status" ? 2 : need(v) === true ? 0 : 1);
  const rest = $derived([...REST].sort((a, b) => order(a.id) - order(b.id)));
  /** 네 번째 자리에 보이는 칸. 이름 셋 가운데 하나를 보고 있으면 없음 */
  const other = $derived(REST.find((v) => v.id === view) ?? null);
  let more = $state(false);
  let moreBox: HTMLElement | undefined = $state();

  $effect(() => {
    // 열려 있던 칸이 이 폴더에 필요 없다고 알게 되면 파일 칸으로(저장해 둔 칸은 그대로라 다른 폴더에서는 다시 열린다)
    if (need(view) === false && view !== opened) view = "files";
  });

  $effect(() => {
    const at = id;
    void runTick;
    api.runPanel(at).then((v) => { if (at === id && Array.isArray(v?.buttons) && Array.isArray(v.suggested)) runInfo = v; }).catch(() => {});
  });
  $effect(() => {
    if (phones !== null) return;
    api.phoneList()
      .then((v) => {
        if (!Array.isArray(v)) return;
        phoneSeen = { at: Date.now(), has: v.length > 0 };
        phones = v.length > 0;
      })
      .catch(() => {});
  });

  // 변경이 끝나면 대화 화면이 '이번 변경'을 열어 달라고 한다(이슈 431)
  $effect(() => {
    const w = ui.panelWant;
    if (w && w.id === id) {
      ui.panelWant = null;
      if (w.view !== "changes") opened = w.view;
      view = w.view; // 저절로 연 것이라 즐겨 보던 칸(KEY)은 바꾸지 않는다
    }
  });

  function pick(v: View) {
    view = v;
    localStorage.setItem(KEY, v);
  }
  function openRest(v: View) {
    more = false;
    opened = v;
    pick(v);
    queueMicrotask(() => tablist?.querySelector<HTMLElement>('[aria-selected="true"]')?.focus());
  }
  const items = () => [...(moreBox?.querySelectorAll<HTMLElement>('[role="menuitem"]') ?? [])];
  function toggle() {
    more = !more;
    if (more) queueMicrotask(() => items()[0]?.focus());
  }
  function menuKey(e: KeyboardEvent) {
    if (!more) return;
    const all = items();
    const at = all.indexOf(document.activeElement as HTMLElement);
    const to = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: all.length - 1 }[e.key];
    if (e.key === "Escape") {
      more = false;
      queueMicrotask(() => moreBox?.querySelector<HTMLElement>("[aria-haspopup]")?.focus());
    } else if (e.key === "Tab") {
      // 메뉴를 닫고 메뉴를 연 버튼에서 다음 칸으로 넘어간다
      moreBox?.querySelector<HTMLElement>("[aria-haspopup]")?.focus();
      more = false;
      return;
    } else if (to !== undefined) all[(to + all.length) % all.length]?.focus();
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
  let panel: HTMLElement | undefined = $state();
  // 좁은 창에서 대화를 덮고 있을 때만 초점과 Esc 를 창처럼 다룬다(공용 처리, RULES 21). 넓은 창에서는 옆에 붙은 칸이다
  $effect(() => {
    if (!overlay || !panel) return;
    const box = panel;
    return untrack(() => modal(box, shut, true).destroy);
  });
  // 넓은 창에서는 옆에 붙어 창 맨 위부터 선다. 대화와 탭 줄이 그만큼 자리를 비운다
  $effect(() => {
    if (overlay) return;
    ui.panelDocked = true;
    return () => (ui.panelDocked = false);
  });
  /** 직접 닫기. 패널을 연 버튼은 열려 있는 동안 없었으니, 다시 나타난 뒤 초점을 돌려준다 */
  async function shut() {
    onclose();
    await flush();
    if (document.activeElement === document.body) document.querySelector<HTMLElement>("[data-open-panel]")?.focus();
  }

  let summaryBusy = false;
  let summaryAgain = false;
  async function loadSummary() {
    if (summaryBusy) {
      summaryAgain = true;
      return;
    }
    summaryBusy = true;
    try {
      do {
        summaryAgain = false;
        try {
          summary = await api.gitSummary(id);
          summaryError = null;
        } catch (e) {
          summary = null;
          summaryError = errText(e);
        }
      } while (summaryAgain);
    } finally {
      summaryBusy = false;
    }
  }

  async function loadPrs() {
    prs = null;
    let got: Prs;
    try {
      got = await api.gitPrs(id);
    } catch (e) {
      got = { state: "error", items: [], detail: errText(e) };
    }
    ui.prsCache[id] = { at: Date.now(), prs: got };
    prs = got;
  }

  const msgTick = $derived(ui.msgTicks[id] ?? 0);
  $effect(() => {
    void msgTick;
    untrack(loadSummary);
  });

  $effect(() => {
    const c = ui.prsCache[id];
    const fresh = c && Date.now() - c.at <= 60_000;
    const open = view === "reviews";
    // 받아 둔 것이 있으면 다른 칸을 보는 중에도 배지에 쓴다
    // prs 를 읽고 쓰는 것은 추적하지 않는다(쓰기가 이 effect 를 다시 부르면 끝없이 받게 됨)
    untrack(() => {
      if (c && !prs) prs = c.prs;
      if (open && !fresh) loadPrs();
    });
  });

  async function reload() {
    if (loading) return;
    loading = true;
    if (view === "files") fileTick++;
    else if (view === "run") runTick++;
    else if (view === "progress") progressTick++;
    else if (view === "history") await loadSummary();
    else await loadPrs();
    // 파일 칸은 다시 그리기만 하니 아주 잠깐이라도 돌아가는 모습을 보여 준다
    setTimeout(() => (loading = false), view === "files" || view === "progress" ? 400 : 0);
  }

  const changed = $derived(summary?.changed.length ?? 0);
  const openPrs = $derived(prs?.items.filter((p) => p.state === "OPEN").length ?? 0);
  const badge = (v: View) => (v === "history" ? changed : v === "reviews" ? openPrs : 0);
  /** 숫자가 붙은 칸을 말로 풀어 쓴 이름표 */
  const badgeLabel = (v: View, n: number) =>
    v === "history" ? t("저장 기록, 기록에 아직 안 남긴 변경 {n}개", { n }) : t("검토 요청, 열린 요청 {n}개", { n });
  const waitingNote = $derived(REST.filter((v) => badge(v.id)).map((v) => badgeLabel(v.id, badge(v.id))).join(". "));
  const folderName = $derived(ui.row(id)?.folder_name ?? t("파일"));

  function barKey(e: KeyboardEvent) {
    if (more) return;
    const list: View[] = [...MAIN.map((v) => v.id), ...(other ? [other.id] : [])];
    const i = list.indexOf(view);
    const at = { ArrowLeft: i - 1, ArrowRight: i + 1, Home: 0, End: list.length - 1 }[e.key];
    if (at === undefined) return;
    e.preventDefault();
    const next = list[(at + list.length) % list.length];
    pick(next);
    // Svelte 는 keydown 을 위에서 한꺼번에 받아 e.currentTarget 이 이 줄이 아닐 수 있다. 묶어 둔 요소를 쓴다(2회차 리뷰)
    queueMicrotask(() => tablist?.querySelector<HTMLElement>('[aria-selected="true"]')?.focus());
  }
</script>

{#if overlay}<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions --><div class="veil" aria-hidden="true" onclick={shut}></div>{/if}
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<aside class="rp" class:overlay bind:this={panel} role={overlay ? "dialog" : undefined} data-side={overlay || undefined} tabindex={overlay ? -1 : undefined} aria-label={t("오른쪽 패널")}>
  <div class="bar">
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="nav" bind:this={moreBox} onkeydown={menuKey} onfocusout={(e) => { if (!moreBox?.contains(e.relatedTarget as Node | null)) more = false; }}>
      <div class="views" bind:this={tablist} role="tablist" aria-label={t("패널 칸")} tabindex="-1" onkeydown={barKey}>
        {#each MAIN as v (v.id)}
          <button class="vb" class:on={view === v.id} type="button" role="tab" id="rp-tab-{v.id}" aria-controls="rp-panel" aria-selected={view === v.id}
            tabindex={view === v.id ? 0 : -1} onclick={() => pick(v.id)}>{t(v.name)}</button>
        {/each}
        {#if other}
          {@const n = badge(other.id)}
          <button class="vb on" type="button" role="tab" id="rp-tab-{other.id}" aria-controls="rp-panel" aria-selected="true" aria-haspopup="menu" aria-expanded={more}
            title={t("다른 칸 고르기")} aria-label={n ? badgeLabel(other.id, n) : undefined} onclick={toggle}>
            <span class="vn">{t(other.name)}</span>{#if n}<span class="badge">{n > 9 ? "9+" : n}</span>{/if}<Caret open />
          </button>
        {/if}
      </div>
      {#if !other}
        <button class="vb" class:open={more} type="button" aria-haspopup="menu" aria-expanded={more} aria-label={waitingNote ? t("더 보기. {what}", { what: waitingNote }) : undefined}
          title={waitingNote || undefined} onclick={toggle}>{t("더 보기")}{#if waitingNote}<span class="dot"></span>{/if}<Caret open /></button>
      {/if}
      {#if more}
        <div class="menu" role="menu" aria-label={t("다른 칸")}>
          {#each rest as v (v.id)}
            {@const n = badge(v.id)}
            <button type="button" role="menuitem" tabindex="-1" aria-current={view === v.id || undefined} onclick={() => openRest(v.id)}>
              <Icon name={v.icon} size={15} />
              <span class="mt"><b>{t(v.name)}</b><span>{t(v.what)}</span></span>
              {#if n}<span class="badge" aria-label={badgeLabel(v.id, n)}>{n > 9 ? "9+" : n}</span>{/if}
            </button>
          {/each}
        </div>
      {/if}
    </div>
    <button class="ib" type="button" title={t("패널 접기")} aria-label={t("패널 접기")} onclick={shut}><Icon name="panel" size={17} /></button>
  </div>

  <div class="head">
    <b title={view === "files" ? ui.row(id)?.folder : undefined}>{view === "files" ? folderName : t(TITLE[view])}</b>
    {#if view === "files" && locked}<button class="lock" type="button" title={t("이 폴더는 AI 가 파일을 바꾸지 않아요. 눌러서 폴더 지침에서 바꿔요.")} aria-label={t("읽기만 폴더, 폴더 지침 열기")} onclick={() => (ui.guiding = id)}>{t("읽기만")}</button>{/if}
    <div class="acts">
      {#if view === "files"}
        <button class="ib" class:dot={guided} type="button" title={guided ? t("폴더 지침(정해 둠)") : t("폴더 지침")} aria-label={guided ? t("폴더 지침, 정해 둠") : t("폴더 지침")} onclick={() => (ui.guiding = id)}><Icon name="guide" size={15} /></button>
        <button class="ib" type="button" title={t("폴더 열기")} aria-label={t("폴더 열기")} onclick={() => api.reveal(id).catch((e) => ui.say(errText(e), true))}><Icon name="folder" size={15} /></button>
      {/if}
      {#if view === "history" && summary?.web}
        <button class="ib" type="button" title={t("클라우드로 넘기기·결과 가져오기")} aria-label={t("클라우드로 넘기기")} onclick={() => (ui.clouding = id)}><Icon name="cloud" size={15} /></button>
        <button class="ib" type="button" title={t("GitHub 에서 보기")} aria-label={t("GitHub 에서 보기")} onclick={() => api.openUrl(summary!.web!).catch((e) => ui.say(errText(e), true))}><Icon name="external" size={15} /></button>
      {/if}
      <!-- 대화 상태 칸은 대화 화면이 늘 새 값을 넘겨 다시 불러올 것이 없다(이슈 300) -->
      {#if view !== "status" && view !== "changes"}<button class="ib" class:spin={loading} type="button" title={t("다시 불러오기")} aria-label={loading ? t("불러오는 중") : t("다시 불러오기")} disabled={loading} onclick={reload}><Icon name="refresh" size={15} /></button>{/if}
    </div>
  </div>

  <div class="content" role="tabpanel" id="rp-panel" aria-labelledby="rp-tab-{view}">
    {#if view === "changes"}
      <ChangePanel {id} {last} {undone} {undonePart} {waiting} {canRevert} {onchanges} {onrevert} />
    {:else if view === "files"}
      <FilePanel {id} {marks} tick={tick + fileTick} />
    {:else if view === "history"}
      <GitHistory {id} {summary} error={summaryError} onchange={() => { fileTick++; loadSummary(); }} />
    {:else if view === "progress"}
      <ProgressPanel {id} tick={progressTick} {changed} {openPrs} />
    {:else if view === "status"}
      <StatusPanel {stat} onsummary={stat && stat.level > 0 ? onsummary : undefined} />
    {:else if view === "run"}
      {#key runTick}<RunPanel {id} />{/key}
    {:else if view === "phone"}
      <PhonePanel />
    {:else}
      <GitReviews {id} {prs} {summary} onchange={() => { loadPrs(); loadSummary(); }} />
    {/if}
  </div>
</aside>

<style>
  .rp { position: absolute; top: 0; right: 0; bottom: 0; z-index: 1; width: var(--panel-w); border-left: 1px solid var(--border); display: flex; flex-direction: column; min-height: 0; font-size: var(--fs-small); background: var(--bg); }
  /* 높이는 대화 탭 줄과 같게: 아래 선이 이어진다 */
  .bar { flex: none; height: 44px; display: flex; align-items: center; justify-content: space-between; gap: 4px; padding: 0 6px; border-bottom: 1px solid var(--border); }
  .nav { position: relative; flex: 1; min-width: 0; display: flex; gap: 1px; }
  .views { min-width: 0; display: flex; gap: 1px; outline: none; }
  .vb {
    flex: none; height: 30px; display: flex; align-items: center; gap: 4px; padding: 0 7px; border: 0; background: none;
    color: var(--text-2); border-radius: var(--r-md); font: inherit; font-weight: 500; white-space: nowrap; cursor: pointer;
  }
  .vb:hover, .vb.open { background: var(--surface-hover); color: var(--text-1); }
  .vb.on { background: var(--surface-selected); color: var(--text-1); }
  .views .vb[aria-haspopup] { flex: 0 1 auto; min-width: 0; }
  .vb :global(svg) { color: var(--text-3); }
  .vn { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .vb:focus-visible { outline: 2px solid var(--focus); outline-offset: -2px; }
  .badge {
    flex: none; min-width: 16px; height: 16px; padding: 0 4px; border-radius: var(--r-md);
    background: var(--badge); color: var(--text-on-badge); font-size: var(--fs-tiny); font-weight: 600; line-height: 16px; text-align: center;
  }
  .dot { flex: none; width: 6px; height: 6px; border-radius: 50%; background: var(--badge); }
  .menu {
    position: absolute; top: calc(100% + 6px); left: 0; z-index: 6; width: 268px; padding: 4px;
    border: 1px solid var(--border); border-radius: var(--r-md); background: var(--surface); display: flex; flex-direction: column; box-shadow: var(--shadow-pop);
  }
  .menu button {
    display: flex; align-items: flex-start; gap: 8px; padding: 8px 10px; border: 0; border-radius: var(--r-sm);
    background: none; color: var(--text-1); font: inherit; font-size: var(--fs-small); text-align: left; cursor: pointer; word-break: keep-all;
  }
  /* 아이콘(15px)은 첫 줄 가운데에: 줄 높이에서 아이콘 높이를 뺀 절반(글자 단계가 바뀌어도 맞음, 이슈 431) */
  .menu button :global(svg) { flex: none; margin-top: calc((1lh - 15px) / 2); color: var(--text-3); }
  .menu button:hover, .menu button:focus-visible { background: var(--surface-hover); }
  .menu button[aria-current] { background: var(--surface-selected); }
  .menu .badge { margin-left: auto; }
  .mt { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .mt span { color: var(--text-2); }
  .head { display: flex; align-items: center; justify-content: space-between; gap: 8px; min-height: 46px; padding: 8px 10px 6px 14px; }
  .head b { color: var(--text-1); font-size: var(--fs-section); min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .acts { display: flex; gap: 2px; flex: none; }
  .ib { width: 28px; height: 28px; display: grid; place-items: center; border: 0; background: none; color: var(--text-3); border-radius: var(--r-sm); cursor: pointer; }
  .ib:hover { background: var(--surface-hover); color: var(--text-1); }
  .ib:disabled { cursor: default; }
  .lock { font-size: var(--fs-small); color: var(--text-2); background: var(--surface-hover); border: 0; border-radius: var(--r-xs); padding: 0 6px; white-space: nowrap; cursor: pointer; }
  .ib.dot { position: relative; }
  .ib.dot::after { content: ""; position: absolute; top: 4px; right: 4px; width: 6px; height: 6px; border-radius: 50%; background: var(--text-2); }
  .ib.spin :global(svg) { animation: rp-spin .8s linear infinite; }
  @keyframes rp-spin { to { transform: rotate(360deg); } }
  @media (prefers-reduced-motion: reduce) { .ib.spin :global(svg) { animation: none; } }
  /* 좁은 창: 대화 위에 덮어서 열고 뒤를 어둡게 한다. 바깥을 누르면 닫힌다(이슈 483) */
  .rp:focus { outline: none; }
  .rp.overlay { z-index: 5; box-shadow: var(--shadow-pop); }
  .veil { position: absolute; inset: 0; z-index: 4; background: var(--veil); }
  .content { flex: 1; min-height: 0; overflow-y: auto; padding: 2px 10px 24px; display: flex; flex-direction: column; }
</style>
