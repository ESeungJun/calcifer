<script lang="ts">
  // 파일 하나의 바뀐 내용(이슈 206): 지운 줄은 빨강, 더한 줄은 초록, 앞뒤 몇 줄만. 사진은 전후를 나란히.
  // 자료는 Rust snapshot::compare 가 마지막 변경의 사본과 지금 파일로 만든다.
  import { api, errText, type FileDiff } from "../app";
  import { t, tk } from "../i18n/index.svelte";

  let { id, path }: { id: string; path: string } = $props();
  let diff = $state<FileDiff | null>(null);
  let error = $state<string | null>(null);

  $effect(() => {
    const at = path;
    diff = null;
    error = null;
    api.changeDiff(id, at)
      .then((d) => at === path && (diff = d))
      .catch((e) => at === path && (error = errText(e)));
  });

  const sign = { same: " ", del: "−", add: "+" } as const;
  const said = { same: "", del: tk("지운 줄"), add: tk("더한 줄") } as const;
</script>

<div class="dv">
  {#if error}
    <p class="msg warn">{error}</p>
  {:else if !diff}
    <p class="msg">{t("비교하는 중…")}</p>
  {:else if diff.kind === "text"}
    {#if diff.office}<p class="msg">{t("문서에서 글만 뽑아 비교했어요. 모양 바뀜은 보이지 않아요.")}</p>{/if}
    {#if diff.same}
      <p class="msg">{t("글은 그대로예요. 저장 시각만 바뀌었을 수 있어요.")}</p>
    {:else}
      {#each diff.hunks as hunk, h}
        {#if h > 0}<div class="gap" aria-hidden="true">⋯</div>{/if}
        <div class="hunk" role="table" aria-label={t("바뀐 곳 {n}", { n: h + 1 })}>
          {#each hunk as l}
            <div class="ln {l.op}" role="row">
              <span class="no" role="cell">{l.old ?? ""}</span>
              <span class="no" role="cell">{l.new ?? ""}</span>
              <span class="sg" role="cell" aria-label={said[l.op] ? t(said[l.op]) : ""}>{sign[l.op]}</span>
              <span class="tx" role="cell">{l.text}</span>
            </div>
          {/each}
        </div>
      {/each}
    {/if}
    {#if diff.cut}<p class="msg cut">{t("바뀐 곳이 많거나 파일이 길어 앞부분만 보여 줘요.")}</p>{/if}
  {:else if diff.kind === "image"}
    <div class="pics">
      <figure>
        <figcaption>{t("바꾸기 전")}</figcaption>
        {#if diff.before}<img src={diff.before} alt={t("{path} 바꾸기 전", { path })} />{:else}<p class="msg">{t("없던 사진이에요.")}</p>{/if}
      </figure>
      <figure>
        <figcaption>{t("지금")}</figcaption>
        {#if diff.after}<img src={diff.after} alt={t("{path} 지금", { path })} />{:else}<p class="msg">{t("지운 사진이에요.")}</p>{/if}
      </figure>
    </div>
  {:else}
    <p class="msg">{diff.reason}</p>
  {/if}
</div>

<style>
  .dv { display: flex; flex-direction: column; gap: 6px; min-width: 0; }
  .msg { margin: 0; color: var(--text-2); text-wrap: pretty; word-break: keep-all; }
  .msg.warn { color: var(--danger-text); }
  .msg.cut { color: var(--text-3); }
  .hunk { border: 1px solid var(--border); border-radius: var(--r-md); overflow-x: auto; }
  .ln {
    display: grid; grid-template-columns: 3.2em 3.2em 1.4em 1fr; min-width: max-content;
    font: var(--fs-small)/1.55 "SF Mono", Menlo, Consolas, monospace; color: var(--text-1);
  }
  .ln.del { background: var(--danger-soft); }
  .ln.add { background: var(--success-soft); }
  .no { color: var(--text-3); text-align: right; padding-right: 8px; user-select: none; }
  .sg { color: var(--text-2); user-select: none; }
  .ln.del .sg { color: var(--danger-text); }
  .ln.add .sg { color: var(--success-text); }
  .tx { white-space: pre; padding-right: 10px; }
  .gap { color: var(--text-3); text-align: center; line-height: 1; }
  .pics { display: grid; grid-template-columns: repeat(auto-fit, minmax(160px, 1fr)); gap: 10px; }
  figure { margin: 0; display: flex; flex-direction: column; gap: 4px; }
  figcaption { font-size: var(--fs-small); color: var(--text-2); }
  img { max-width: 100%; height: auto; border-radius: var(--r-md); border: 1px solid var(--border); }
</style>
