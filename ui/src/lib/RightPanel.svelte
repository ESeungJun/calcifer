<script lang="ts">
  // 오른쪽 패널(이슈 111): 위쪽 아이콘 줄로 칸을 바꾼다(파일 · 저장 기록 · 검토 요청). 칸마다 제목 줄과 아이콘 버튼.
  // 저장 기록은 대화가 끝날 때(tick)마다 다시 읽고, 검토 요청은 네트워크를 쓰니 칸을 열 때와 '다시 불러오기' 때만 읽는다.
  import { api, errText, type GitSummary, type Prs } from "../app";
  import FilePanel from "./FilePanel.svelte";
  import GitHistory from "./GitHistory.svelte";
  import GitReviews from "./GitReviews.svelte";
  import Icon, { type IconName } from "./Icon.svelte";
  import { ui } from "./store.svelte";

  let { id, marks, tick, onclose }: { id: string; marks: [string[], string[]]; tick: number; onclose: () => void } = $props();

  type View = "files" | "history" | "reviews";
  const KEY = "moru.panel";
  let view = $state<View>((localStorage.getItem(KEY) as View) || "files");
  let summary = $state<GitSummary | null>(null);
  let prs = $state<Prs | null>(null);
  let prsAt = 0;
  let fileTick = $state(0);

  const VIEWS: { id: View; icon: IconName; name: string }[] = [
    { id: "files", icon: "files", name: "파일" },
    { id: "history", icon: "commit", name: "저장 기록(커밋)" },
    { id: "reviews", icon: "pr", name: "검토 요청(PR)" },
  ];
  const TITLE: Record<View, string> = { files: "", history: "저장 기록", reviews: "검토 요청" };

  function pick(v: View) {
    view = v;
    localStorage.setItem(KEY, v);
  }

  async function loadSummary() {
    try {
      summary = await api.gitSummary(id);
    } catch (e) {
      ui.say(errText(e), true);
    }
  }

  async function loadPrs() {
    prsAt = Date.now();
    prs = null;
    try {
      prs = await api.gitPrs(id);
    } catch (e) {
      prs = { state: "error", items: [], detail: errText(e) };
    }
  }

  $effect(() => {
    void tick;
    void id;
    loadSummary();
  });

  // 대화가 바뀌면 검토 요청을 새로, 같은 대화에서는 1분 안에 다시 열면 받아 둔 것을 쓴다
  let prsFor = "";
  $effect(() => {
    if (view !== "reviews") return;
    if (prsFor !== id || Date.now() - prsAt > 60_000) {
      prsFor = id;
      loadPrs();
    }
  });

  function reload() {
    if (view === "files") fileTick++;
    else if (view === "history") loadSummary();
    else loadPrs();
  }

  const changed = $derived(summary?.changed.length ?? 0);
  const openPrs = $derived(prs?.items.filter((p) => p.state === "OPEN").length ?? 0);
  const badge = (v: View) => (v === "history" ? changed : v === "reviews" ? openPrs : 0);
  const folderName = $derived(ui.row(id)?.folder_name ?? "파일");

  function barKey(e: KeyboardEvent) {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    e.preventDefault();
    const i = VIEWS.findIndex((v) => v.id === view);
    const next = VIEWS[(i + (e.key === "ArrowRight" ? 1 : -1) + VIEWS.length) % VIEWS.length].id;
    pick(next);
    queueMicrotask(() => (e.currentTarget as HTMLElement | null)?.querySelector<HTMLElement>('[aria-selected="true"]')?.focus());
  }
</script>

<aside class="rp" aria-label="오른쪽 패널">
  <div class="bar">
    <div class="views" role="tablist" aria-label="패널 칸" tabindex="-1" onkeydown={barKey}>
      {#each VIEWS as v (v.id)}
        {@const n = badge(v.id)}
        <button class="vb" class:on={view === v.id} type="button" role="tab" aria-selected={view === v.id}
          tabindex={view === v.id ? 0 : -1} title={v.name} aria-label={n ? `${v.name}, ${n}개` : v.name} onclick={() => pick(v.id)}>
          <Icon name={v.icon} size={17} />
          {#if n}<span class="badge">{n > 99 ? "99+" : n}</span>{/if}
        </button>
      {/each}
    </div>
    <button class="vb" type="button" title="패널 접기" aria-label="패널 접기" onclick={onclose}><Icon name="panel" size={17} /></button>
  </div>

  <div class="head">
    <b title={view === "files" ? ui.row(id)?.folder : undefined}>{view === "files" ? folderName : TITLE[view]}</b>
    <div class="acts">
      {#if view === "files"}
        <button class="ib" type="button" title="폴더 열기" aria-label="폴더 열기" onclick={() => api.reveal(id).catch((e) => ui.say(errText(e), true))}><Icon name="folder" size={15} /></button>
      {/if}
      {#if view === "history" && summary?.web}
        <button class="ib" type="button" title="GitHub 에서 보기" aria-label="GitHub 에서 보기" onclick={() => api.openUrl(summary!.web!).catch((e) => ui.say(errText(e), true))}><Icon name="external" size={15} /></button>
      {/if}
      <button class="ib" type="button" title="다시 불러오기" aria-label="다시 불러오기" onclick={reload}><Icon name="refresh" size={15} /></button>
    </div>
  </div>

  <div class="content" role="tabpanel">
    {#if view === "files"}
      <FilePanel {id} {marks} tick={tick + fileTick} />
    {:else if view === "history"}
      <GitHistory {id} {summary} />
    {:else}
      <GitReviews {prs} branch={summary?.branch ?? null} />
    {/if}
  </div>
</aside>

<style>
  .rp { width: 292px; flex: none; border-left: 1px solid var(--border); display: flex; flex-direction: column; min-height: 0; font-size: var(--fs-small); background: var(--bg); }
  .bar { display: flex; align-items: center; justify-content: space-between; gap: 4px; padding: 6px 8px; border-bottom: 1px solid var(--border); }
  .views { display: flex; gap: 2px; outline: none; }
  .vb {
    position: relative; width: 34px; height: 30px; display: grid; place-items: center; border: 0; background: none;
    color: var(--text-3); border-radius: var(--r-md); cursor: pointer;
  }
  .vb:hover { background: var(--surface-hover); color: var(--text-1); }
  .vb.on { background: var(--surface-selected); color: var(--text-1); }
  .vb:focus-visible { outline: 2px solid var(--focus); outline-offset: -2px; }
  .badge {
    position: absolute; top: 2px; right: 1px; min-width: 15px; height: 15px; padding: 0 4px; border-radius: 8px;
    background: var(--accent); color: var(--text-on-primary); font-size: var(--fs-tiny); font-weight: 600; line-height: 15px; text-align: center;
  }
  .head { display: flex; align-items: center; justify-content: space-between; gap: 8px; padding: 10px 10px 8px 14px; }
  .head b { color: var(--text-1); min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .acts { display: flex; gap: 2px; flex: none; }
  .ib { width: 28px; height: 28px; display: grid; place-items: center; border: 0; background: none; color: var(--text-3); border-radius: var(--r-sm); cursor: pointer; }
  .ib:hover { background: var(--surface-hover); color: var(--text-1); }
  .content { flex: 1; min-height: 0; overflow-y: auto; padding: 0 10px 12px; display: flex; flex-direction: column; }
</style>
