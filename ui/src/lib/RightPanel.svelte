<script lang="ts" module>
  // 폰·에뮬레이터가 잡혔는지(이슈 401). 패널은 대화마다 새로 만들어지니 30초 동안은 받아 둔 답을 쓴다
  let phoneSeen: { at: number; has: boolean } | null = null;
  /** 시험에서 받아 둔 답을 지운다 */
  export function forgetPhones() {
    phoneSeen = null;
  }
</script>

<script lang="ts">
  // 오른쪽 패널(이슈 111): 위쪽 아이콘 줄로 칸을 바꾼다(파일, 진행 상황, 대화 상태, 저장 기록, 검토 요청, 실행, 폰 화면). 칸마다 제목 줄과 아이콘 버튼.
  // 패널은 대화마다 새로 만들어진다(App 의 {#key}). 저장 기록은 대화 내용이 바뀔 때(msgTicks)만 다시 읽고(활동마다 읽지 않음),
  // 읽는 중에 또 오면 끝난 뒤 한 번만 더 읽는다. 검토 요청은 네트워크를 쓰니 받아 둔 것을 1분 동안 쓴다(ui.prsCache).
  import { untrack } from "svelte";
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

  const VIEWS: { id: View; icon: IconName; name: string }[] = [
    { id: "changes", icon: "diff", name: tk("이번 변경") },
    { id: "files", icon: "files", name: tk("파일") },
    { id: "progress", icon: "tasks", name: tk("진행 상황·할 일") },
    { id: "status", icon: "usage", name: tk("대화 상태(맥락·토큰)") },
    { id: "history", icon: "commit", name: tk("저장 기록(커밋)") },
    { id: "reviews", icon: "pr", name: tk("검토 요청(PR)") },
    { id: "run", icon: "terminal", name: tk("실행 버튼·명령 창") },
    { id: "phone", icon: "phone", name: tk("폰 화면") },
  ];
  /** 고른 칸 단추에 함께 보이는 짧은 이름(이슈 442). 292px 한 줄에 들어가게 짧게 두고, 일곱 칸부터는 자리가 없어 아이콘만 보인다(아래 제목이 이름을 알려 준다) */
  const SHORT: Record<View, string> = { changes: tk("변경"), files: tk("파일"), progress: tk("할 일"), status: tk("상태"), history: tk("기록"), reviews: tk("검토"), run: tk("실행"), phone: tk("폰") };
  const TITLE: Record<View, string> = { changes: tk("이번 변경"), files: "", progress: tk("진행 상황"), status: tk("대화 상태"), history: tk("저장 기록"), reviews: tk("검토 요청"), run: tk("실행"), phone: tk("폰 화면") };
  /** 숨은 칸을 '더 보기'에서 고를 때 보이는 풀이: 언제 늘 보이게 되는지(이슈 401) */
  const WHEN: Partial<Record<View, string>> = {
    history: tk("기록을 시작한 폴더에서는 늘 보여요"),
    reviews: tk("GitHub 과 이은 폴더에서는 늘 보여요"),
    run: tk("실행할 파일이 있는 폴더에서는 늘 보여요"),
    phone: tk("폰이나 에뮬레이터가 연결되면 늘 보여요"),
  };

  // 칸마다 보일지(이슈 401). 파일·진행·대화 상태는 늘, 나머지는 그 폴더에 필요할 때만.
  // null 은 아직 모름: 칸을 내놓지도, 열려 있던 칸을 닫지도 않는다
  let runInfo = $state<RunInfo | null>(null);
  let phones = $state<boolean | null>(phoneSeen && Date.now() - phoneSeen.at < 30_000 ? phoneSeen.has : null);
  function need(v: View): boolean | null {
    if (v === "history") return summary ? summary.state !== "not_repo" && summary.state !== "no_git" : null;
    if (v === "reviews") return summary ? !!summary.web || !!prs?.items?.length : null;
    if (v === "run") return runInfo ? runInfo.buttons.length > 0 || runInfo.suggested.length > 0 || runInfo.needs_prep || runInfo.status.running : null;
    if (v === "phone") return phones;
    return true;
  }
  /** '더 보기'에서 연 칸. 조건이 맞지 않아도 이 대화에서는 둔다 */
  let opened = $state<View | null>(null);
  const shown = $derived(VIEWS.filter((v) => need(v.id) === true || v.id === view));
  const hidden = $derived(VIEWS.filter((v) => !shown.includes(v)));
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
      view = w.view; // 저절로 연 것이라 즐겨 보던 칸(KEY)은 바꾸지 않는다
    }
  });

  function pick(v: View) {
    view = v;
    localStorage.setItem(KEY, v);
  }
  function openHidden(v: View) {
    more = false;
    opened = v;
    pick(v);
    queueMicrotask(() => tablist?.querySelector<HTMLElement>('[aria-selected="true"]')?.focus());
  }
  function moreKey(e: KeyboardEvent) {
    if (e.key !== "Escape" || !more) return;
    e.stopPropagation();
    more = false;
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
  /** 배지가 있는 칸의 이름표(칸 이름까지 한 문장). 배지는 저장 기록·검토 요청에만 붙는다 */
  const badgeLabel = (v: View, n: number) =>
    v === "history" ? t("저장 기록(커밋), 기록에 아직 안 남긴 변경 {n}개", { n }) : t("검토 요청(PR), 열린 요청 {n}개", { n });
  const folderName = $derived(ui.row(id)?.folder_name ?? t("파일"));

  function barKey(e: KeyboardEvent) {
    const list = shown;
    const i = list.findIndex((v) => v.id === view);
    const at = { ArrowLeft: i - 1, ArrowRight: i + 1, Home: 0, End: list.length - 1 }[e.key];
    if (at === undefined) return;
    e.preventDefault();
    const next = list[(at + list.length) % list.length].id;
    pick(next);
    // Svelte 는 keydown 을 위에서 한꺼번에 받아 e.currentTarget 이 이 줄이 아닐 수 있다. 묶어 둔 요소를 쓴다(2회차 리뷰)
    queueMicrotask(() => tablist?.querySelector<HTMLElement>('[aria-selected="true"]')?.focus());
  }
</script>

<aside class="rp" class:overlay aria-label={t("오른쪽 패널")}>
  <div class="bar">
    <div class="views" bind:this={tablist} role="tablist" aria-label={t("패널 칸")} tabindex="-1" onkeydown={barKey}>
      {#each shown as v (v.id)}
        {@const n = badge(v.id)}
        {@const label = n ? badgeLabel(v.id, n) : t(v.name)}
        <button class="vb" class:on={view === v.id} type="button" role="tab" id="rp-tab-{v.id}" aria-controls="rp-panel" aria-selected={view === v.id}
          tabindex={view === v.id ? 0 : -1} title={label} aria-label={label} onclick={() => pick(v.id)}>
          <Icon name={v.icon} size={17} />
          {#if view === v.id && shown.length < 7}<span class="vn">{t(SHORT[v.id])}</span>{/if}
          {#if n}<span class="badge">{n > 9 ? "9+" : n}</span>{/if}
        </button>
      {/each}
    </div>
    <!-- 이 폴더에 필요 없어 숨긴 칸은 '더 보기'에서 연다(이슈 401) -->
    {#if hidden.length}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <span class="more" bind:this={moreBox} onkeydown={moreKey} onfocusout={(e) => { if (!moreBox?.contains(e.relatedTarget as Node | null)) more = false; }}>
        <button class="mb" type="button" aria-haspopup="menu" aria-expanded={more} aria-label={t("더 보기")} title={t("더 보기")} onclick={() => (more = !more)}>{#if shown.length > 4}<Icon name="dots" size={15} />{:else}{t("더 보기")}{/if}</button>
        {#if more}
          <div class="menu" role="menu" aria-label={t("숨은 칸")}>
            {#each hidden as v (v.id)}
              <button type="button" role="menuitem" onclick={() => openHidden(v.id)}>
                <Icon name={v.icon} size={15} />
                <span class="mt"><b>{t(v.name)}</b>{#if WHEN[v.id]}<span>{t(WHEN[v.id]!)}</span>{/if}</span>
              </button>
            {/each}
          </div>
        {/if}
      </span>
    {/if}
    <button class="vb" type="button" title={t("패널 접기")} aria-label={t("패널 접기")} onclick={onclose}><Icon name="panel" size={17} /></button>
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
  .rp { width: 292px; flex: none; border-left: 1px solid var(--border); display: flex; flex-direction: column; min-height: 0; font-size: var(--fs-small); background: var(--bg); }
  .bar { display: flex; align-items: center; justify-content: space-between; gap: 4px; padding: 6px 8px; border-bottom: 1px solid var(--border); }
  .views { flex: 1; min-width: 0; display: flex; gap: 1px; outline: none; }
  .vb {
    position: relative; flex: none; width: 32px; height: 30px; display: flex; align-items: center; justify-content: center; border: 0; background: none;
    color: var(--text-3); border-radius: var(--r-md); cursor: pointer;
  }
  .vb:hover { background: var(--surface-hover); color: var(--text-1); }
  .views .vb { flex: 0 100 32px; min-width: 24px; }
  .vb.on { background: var(--surface-selected); color: var(--text-1); }
  /* 고른 칸은 이름까지. 숫자는 이름을 가리지 않게 옆에 놓는다 */
  .views .vb.on:has(.vn) { flex: 0 1 auto; width: auto; gap: 4px; padding: 0 6px; }
  .vn { min-width: 0; overflow: hidden; font-size: var(--fs-small); font-weight: 600; white-space: nowrap; }
  .vb.on:has(.vn) .badge { flex: none; position: static; }
  .vb:focus-visible { outline: 2px solid var(--focus); outline-offset: -2px; }
  .badge {
    position: absolute; top: 2px; right: 1px; min-width: 15px; height: 15px; padding: 0 4px; border-radius: var(--r-md);
    background: var(--badge); color: var(--text-on-badge); font-size: var(--fs-tiny); font-weight: 600; line-height: 15px; text-align: center;
  }
  .more { position: relative; margin-left: auto; }
  .mb {
    display: flex; align-items: center; height: 26px; padding: 0 8px; border: 1px solid var(--border); border-radius: var(--r-md); background: none;
    color: var(--text-2); font: inherit; font-size: var(--fs-tiny); white-space: nowrap; cursor: pointer;
  }
  .mb:hover, .mb[aria-expanded="true"] { background: var(--surface-hover); color: var(--text-1); }
  .mb:focus-visible { outline: 2px solid var(--focus); outline-offset: 1px; }
  .menu {
    position: absolute; top: calc(100% + 6px); right: 0; z-index: 6; width: 268px; padding: 4px;
    border: 1px solid var(--border); border-radius: var(--r-md); background: var(--surface); display: flex; flex-direction: column; box-shadow: var(--shadow-pop);
  }
  .menu button {
    display: flex; align-items: flex-start; gap: 8px; padding: 8px 10px; border: 0; border-radius: var(--r-sm);
    background: none; color: var(--text-1); font: inherit; font-size: var(--fs-small); text-align: left; cursor: pointer; word-break: keep-all;
  }
  /* 아이콘(15px)은 첫 줄 가운데에: 줄 높이에서 아이콘 높이를 뺀 절반(글자 단계가 바뀌어도 맞음, 이슈 431) */
  .menu button :global(svg) { flex: none; margin-top: calc((1lh - 15px) / 2); color: var(--text-3); }
  .menu button:hover, .menu button:focus-visible { background: var(--surface-hover); }
  .mt { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .mt span { color: var(--text-2); }
  .head { display: flex; align-items: center; justify-content: space-between; gap: 8px; padding: 10px 10px 8px 14px; }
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
  /* 좁은 창: 대화 위에 덮어서 연다 */
  .rp.overlay { position: absolute; top: 0; right: 0; bottom: 0; z-index: 5; border-left: 1px solid var(--border-strong); }
  .content { flex: 1; min-height: 0; overflow-y: auto; padding: 2px 10px 24px; display: flex; flex-direction: column; }
</style>
