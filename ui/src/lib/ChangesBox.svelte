<script lang="ts">
  import Caret from "./Caret.svelte";
  // 바뀐 내용 보기(이슈 206): 마지막 변경에서 바뀐 파일 목록과 파일마다 전후 비교. 읽기만 한다.
  import { api, errText, type Changes } from "../app";
  import DiffView from "./DiffView.svelte";
  import { ui } from "./store.svelte";
  import { t, tk } from "../i18n/index.svelte";

  let { id, onclose, onrevert }: { id: string; onclose: () => void; onrevert: () => void } = $props();
  let changes = $state<Changes | null>(null);
  let open = $state<Record<string, boolean>>({});
  let box: HTMLElement | undefined = $state();

  $effect(() => {
    api.revertPreview(id)
      .then((c) => {
        changes = c;
        const first = [...c.modified, ...c.added, ...c.removed][0];
        if (first) open[first] = true;
      })
      .catch((e) => {
        ui.say(errText(e), true);
        onclose();
      });
  });

  $effect(() => {
    box?.focus();
  });

  const all = $derived(changes ? [...changes.modified, ...changes.added, ...changes.removed] : []);

  function tag(p: string) {
    if (changes?.added.includes(p)) return ["new", tk("새 파일")];
    if (changes?.modified.includes(p)) return ["mod", tk("바뀐 파일")];
    return ["del", tk("지운 파일")];
  }
</script>

<div class="veil" role="presentation" onclick={onclose}>
  <div class="box" role="dialog" aria-modal="true" aria-label={t("바뀐 내용")} tabindex="-1" bind:this={box}
    onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.key === "Escape" && onclose()}>
    <h2>{t("바뀐 내용")}</h2>
    {#if !changes}
      <p>{t("바뀐 파일을 살펴보는 중이에요.")}</p>
    {:else if !all.length}
      <p>{t("바뀐 파일이 없어요.")}</p>
    {:else}
      <p>{t("마지막 변경에서 바뀐 파일이에요. 파일 이름을 누르면 바꾸기 전과 지금을 비교해요.")}</p>
      <div class="list">
        {#each all as p (p)}
          {@const [k, label] = tag(p)}
          <section class="f">
            <button class="hd" type="button" aria-expanded={!!open[p]} onclick={() => (open[p] = !open[p])}>
              <span class="caret" aria-hidden="true"><Caret open={!!open[p]} /></span>
              <span class="tag {k}">{t(label)}</span><code>{p}</code>
            </button>
            {#if open[p]}<div class="body"><DiffView {id} path={p} /></div>{/if}
          </section>
        {/each}
      </div>
    {/if}
    <div class="acts">
      {#if all.length}<button class="btn" type="button" onclick={onrevert}>{t("변경 되돌리기")}</button>{/if}
      <button class="btn primary" type="button" onclick={onclose}>{t("닫기")}</button>
    </div>
  </div>
</div>

<style>
  .veil { position: fixed; inset: 0; z-index: 40; display: grid; place-items: center; background: color-mix(in srgb, var(--text-1) 35%, transparent); }
  .box { width: min(760px, 94vw); max-height: 86vh; display: flex; flex-direction: column; gap: 10px; background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-lg); padding: 18px 20px; }
  .box:focus { outline: none; }
  h2 { margin: 0; font-size: var(--fs-section); }
  p { margin: 0; color: var(--text-2); text-wrap: pretty; word-break: keep-all; }
  .list { overflow-y: auto; display: flex; flex-direction: column; gap: 6px; min-height: 0; }
  .f { display: flex; flex-direction: column; gap: 6px; }
  .hd { display: flex; gap: 8px; align-items: center; border: 0; background: none; padding: 4px 2px; text-align: left; cursor: pointer; color: var(--text-1); border-radius: var(--r-sm); }
  .hd:hover { background: var(--surface-hover); }
  .caret { width: 10px; flex: none; display: inline-grid; place-items: center; color: var(--text-3); font-size: var(--fs-tiny); }
  .hd code { font: var(--fs-small)/1.4 "SF Mono", Menlo, monospace; overflow-wrap: anywhere; min-width: 5em; }
  .body { padding: 0 0 6px 18px; }
  .tag { font-size: var(--fs-tiny); font-weight: 600; border-radius: var(--r-xs); padding: 1px 6px; flex: none; }
  .tag.new { background: var(--accent-soft); color: var(--accent-text); }
  .tag.mod { background: var(--surface-hover); color: var(--text-2); }
  .tag.del { background: var(--surface-hover); color: var(--danger); }
  .acts { display: flex; justify-content: flex-end; gap: 8px; margin-top: 4px; }
  .btn { font-weight: 500; font-size: var(--fs-small); color: var(--text-1); background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-md); padding: 8px 12px; cursor: pointer; }
  .btn.primary { background: var(--primary); color: var(--text-on-primary); border-color: var(--primary); }
</style>
