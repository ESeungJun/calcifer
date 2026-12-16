<script lang="ts">
  // 나눈 계획 카드(이슈 145): AI 가 '## 나눠 맡길 일'로 나눈 일을 줄마다 따로 된 작업 공간에 맡기고,
  // 맡긴 뒤에는 줄마다 그 대화의 진행을 보여 준다.
  import { api, errText, type SplitJob, type Status } from "../app";
  import type { Part } from "./split";
  import { ui } from "./store.svelte";
  import StatusIcon from "./StatusIcon.svelte";

  let {
    id,
    index,
    parts,
    onsplit,
  }: {
    id: string;
    index: number;
    parts: Part[];
    /** 고른 일을 맡긴다(입력창에서 고른 AI 로). 일하는 중이면 없다 */
    onsplit?: (index: number, parts: Part[]) => Promise<boolean>;
  } = $props();

  let jobs = $state<SplitJob[] | null>(null);
  // svelte-ignore state_referenced_locally
  let picked = $state<string[]>(parts.map((p) => p.title));
  let busy = $state(false);

  const STATE: Record<Status | "gone", string> = {
    running: "하는 중",
    queued: "차례 기다림",
    waiting: "확인해 주세요",
    unread: "끝남, 새 답",
    failed: "끝나지 못함",
    idle: "끝남",
    gone: "지운 대화",
  };

  const tick = $derived(ui.ticks[id] ?? 0);
  $effect(() => {
    void tick;
    api.splitList(id).then((m) => (jobs = m[String(index)] ?? null)).catch(() => {});
  });

  const rows = $derived((jobs ?? []).map((j) => ({ ...j, row: ui.row(j.chat) })));
  const finished = $derived(rows.filter((r) => r.row && (r.row.status === "idle" || r.row.status === "unread")).length);

  async function go() {
    if (!onsplit) return;
    busy = true;
    try {
      if (await onsplit(index, parts.filter((p) => picked.includes(p.title)))) {
        jobs = (await api.splitList(id))[String(index)] ?? null;
      }
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      busy = false;
    }
  }
</script>

<div class="card split" role="group" aria-label="나눈 계획">
  {#if jobs}
    <div class="head"><b>나눠 맡긴 일</b><span>{finished}/{rows.length} 끝남</span></div>
    {#each rows as r (r.chat)}
      <div class="line">
        <StatusIcon status={r.row ? (r.row.status === "idle" ? "none" : r.row.status) : "none"} />
        <span class="title">{r.title}</span>
        <small>({STATE[r.row?.status ?? "gone"]})</small>
        {#if r.row}
          <span class="gap"></span>
          <button class="link" type="button" onclick={() => ui.open(r.chat)}>열기</button>
          <button class="link" type="button" disabled={r.row.status === "running" || r.row.status === "queued"}
            onclick={() => (ui.merging = { id: r.chat })}>원래 폴더에 넣기</button>
        {/if}
      </div>
    {/each}
    <p class="sub">일마다 폴더 사본에서 따로 해요. 끝난 일부터 '원래 폴더에 넣기'로 넣어 주세요.</p>
  {:else}
    <div class="head"><b>나눈 계획</b><span>{parts.length}개</span></div>
    {#each parts as p (p.title)}
      <label class="line pick">
        <input type="checkbox" value={p.title} bind:group={picked} />
        <span class="title">{p.title}</span>
        <span class="task">{p.task}</span>
      </label>
    {/each}
    <p class="sub">고른 일마다 폴더 사본을 만들어 다른 AI 에게 동시에 맡겨요. 원래 폴더는 그대로예요.</p>
    <div class="acts">
      <button class="btn primary" type="button" disabled={!onsplit || busy || picked.length < 2} onclick={go}>
        {busy ? "맡기는 중…" : `${picked.length}개로 나눠서 맡기기`}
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
