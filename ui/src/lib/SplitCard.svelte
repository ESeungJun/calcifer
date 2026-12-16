<script lang="ts">
  // 나눈 계획 카드(이슈 145): AI 가 '## 나눠 맡길 일'로 나눈 일을 줄마다 따로 된 작업 공간에 맡기고,
  // 맡긴 뒤에는 줄마다 그 대화의 진행을 보여 준다.
  // route 면 폴더마다 맡기기(이슈 178): '## 폴더별로 맡길 일'의 줄마다 그 폴더에 새 대화를 만들어 맡긴다.
  import { api, errText, type Status } from "../app";
  import type { Part } from "./split";
  import { ui } from "./store.svelte";
  import StatusIcon from "./StatusIcon.svelte";
  import { t, tk } from "../i18n/index.svelte";

  let {
    id,
    index,
    parts,
    onsplit,
    route = false,
  }: {
    id: string;
    index: number;
    parts: Part[];
    /** 폴더마다 맡기기(이슈 178) */
    route?: boolean;
    /** 고른 일을 맡긴다(입력창에서 고른 AI 로). 일하는 중이면 없다 */
    onsplit?: (index: number, parts: Part[]) => Promise<boolean>;
  } = $props();

  let jobs = $state<{ title: string; chat: string }[] | null>(null);
  const min = $derived(route ? 1 : 2);

  async function load(): Promise<{ title: string; chat: string }[] | null> {
    if (route) {
      const m = await api.routeList(id);
      return m[String(index)]?.map((j) => ({ title: j.folder, chat: j.chat })) ?? null;
    }
    return (await api.splitList(id))[String(index)] ?? null;
  }
  // svelte-ignore state_referenced_locally
  let picked = $state<string[]>(parts.map((p) => p.title));
  let busy = $state(false);

  const STATE: Record<Status | "gone", string> = {
    running: tk("하는 중"),
    queued: tk("차례 기다림"),
    waiting: tk("확인해 주세요"),
    unread: tk("끝남, 새 답"),
    failed: tk("끝나지 못함"),
    idle: tk("끝남"),
    gone: tk("지운 대화"),
  };

  const tick = $derived(ui.ticks[id] ?? 0);
  $effect(() => {
    void tick;
    load().then((j) => (jobs = j)).catch(() => {});
  });

  const rows = $derived((jobs ?? []).map((j) => ({ ...j, row: ui.row(j.chat) })));
  const finished = $derived(rows.filter((r) => r.row && (r.row.status === "idle" || r.row.status === "unread")).length);

  async function go() {
    if (!onsplit) return;
    busy = true;
    try {
      if (await onsplit(index, parts.filter((p) => picked.includes(p.title)))) {
        jobs = await load();
      }
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      busy = false;
    }
  }
</script>

<div class="card split" role="group" aria-label={route ? t("폴더별 계획") : t("나눈 계획")}>
  {#if jobs}
    <div class="head"><b>{route ? t("폴더마다 맡긴 일") : t("나눠 맡긴 일")}</b><span>{t("{done}/{total} 끝남", { done: finished, total: rows.length })}</span></div>
    {#each rows as r (r.chat)}
      <div class="line">
        <StatusIcon status={r.row ? (r.row.status === "idle" ? "none" : r.row.status) : "none"} />
        <span class="title">{r.title}</span>
        <small>({t(STATE[r.row?.status ?? "gone"])})</small>
        {#if r.row}
          <span class="gap"></span>
          <button class="link" type="button" onclick={() => ui.open(r.chat)}>{t("열기")}</button>
          {#if !route}
            <button class="link" type="button" disabled={r.row.status === "running" || r.row.status === "queued"}
              onclick={() => (ui.merging = { id: r.chat })}>{t("원래 폴더에 넣기")}</button>
          {/if}
        {/if}
      </div>
    {/each}
    {#if route}
      <p class="sub">{t("폴더마다 대화를 따로 만들어 맡겼어요. 바꾸기 전 계획은 그 대화에서 확인해 주세요.")}</p>
    {:else}
      <p class="sub">{t("일마다 폴더 사본에서 따로 해요. 끝난 일부터 '원래 폴더에 넣기'로 넣어 주세요.")}</p>
    {/if}
  {:else}
    <div class="head"><b>{route ? t("폴더별 계획") : t("나눈 계획")}</b><span>{t("{n}개", { n: parts.length })}</span></div>
    {#each parts as p (p.title)}
      <label class="line pick">
        <input type="checkbox" value={p.title} bind:group={picked} />
        <span class="title">{p.title}</span>
        <span class="task">{p.task}</span>
      </label>
    {/each}
    {#if route}
      <p class="sub">{t("고른 폴더마다 새 대화를 만들어 맡겨요. 일은 그 폴더 안에서만 하고, 바꾸기 전에 계획을 확인받아요.")}</p>
    {:else}
      <p class="sub">{t("고른 일마다 폴더 사본을 만들어 다른 AI 에게 동시에 맡겨요. 원래 폴더는 그대로예요.")}</p>
    {/if}
    <div class="acts">
      <button class="btn primary" type="button" disabled={!onsplit || busy || picked.length < min} onclick={go}>
        {busy ? t("맡기는 중…") : route ? t("폴더 {n}곳에 맡기기", { n: picked.length }) : t("{n}개로 나눠서 맡기기", { n: picked.length })}
      </button>
    </div>
  {/if}
</div>

<style>
  .split { display: flex; flex-direction: column; gap: 6px; border: 1px solid var(--border); border-radius: var(--r-md); padding: 10px 12px; background: var(--surface); word-break: keep-all; }
  .head { display: flex; gap: 8px; align-items: baseline; }
  .head span { color: var(--text-3); font-size: var(--fs-small); }
  .line { display: flex; gap: 6px; align-items: baseline; flex-wrap: wrap; font-size: var(--fs-small); }
  .line .title { font-weight: 500; }
  .line .task { flex-basis: 100%; padding-left: 22px; color: var(--text-2); text-wrap: pretty; }
  .line small { color: var(--text-3); }
  .gap { flex: 1; }
  .sub { margin: 0; color: var(--text-3); font-size: var(--fs-small); text-wrap: pretty; }
  .acts { display: flex; justify-content: flex-end; }
  .link { background: none; border: 0; padding: 0; color: var(--accent-text); font-size: var(--fs-small); cursor: pointer; }
  .link:disabled { color: var(--text-3); cursor: default; }
  .btn { font-weight: 500; font-size: var(--fs-small); color: var(--text-1); background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-md); padding: 7px 11px; cursor: pointer; }
  .btn.primary { background: var(--primary); color: var(--text-on-primary); border-color: var(--primary); }
  .btn:disabled { opacity: .5; cursor: default; }
</style>
