<script lang="ts">
  // 되돌리기: 마지막 변경에서 바뀐 파일을 고른다. 다 고르면 통째로, 일부면 그 파일만(F14).
  import { api, errText, type Changes } from "../app";
  import { ui } from "./store.svelte";

  let { id, onclose }: { id: string; onclose: () => void } = $props();
  let changes = $state<Changes | null>(null);
  let picked = $state<Record<string, boolean>>({});
  let busy = $state(false);

  $effect(() => {
    api.revertPreview(id)
      .then((c) => {
        changes = c;
        for (const p of [...c.added, ...c.modified, ...c.removed]) picked[p] = true;
      })
      .catch((e) => {
        ui.say(errText(e), true);
        onclose();
      });
  });

  const all = $derived(changes ? [...changes.added, ...changes.modified, ...changes.removed] : []);
  const chosen = $derived(all.filter((p) => picked[p]));

  function tag(p: string) {
    if (changes?.added.includes(p)) return ["new", "새 파일"];
    if (changes?.modified.includes(p)) return ["mod", "바뀐 파일"];
    return ["del", "지운 파일"];
  }

  async function run() {
    busy = true;
    try {
      const msg = await api.revert(id, chosen.length === all.length ? null : chosen);
      ui.say(msg);
      onclose();
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      busy = false;
    }
  }
</script>

<div class="veil" role="presentation" onclick={onclose}>
  <div class="box" role="dialog" aria-modal="true" aria-label="변경 되돌리기" tabindex="-1"
    onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.key === "Escape" && onclose()}>
    <h2>변경 되돌리기</h2>
    {#if !changes}
      <p>바뀐 파일을 살펴보는 중이에요.</p>
    {:else if !all.length}
      <p>되돌릴 변경이 없어요.</p>
    {:else}
      <p>되돌릴 파일을 골라 주세요. 지금 내용은 지우지 않고 따로 보관해요.</p>
      <div class="list">
        {#each all as p (p)}
          {@const [k, t] = tag(p)}
          <label class="f"><input type="checkbox" bind:checked={picked[p]} /><span class="tag {k}">{t}</span><code>{p}</code></label>
        {/each}
      </div>
    {/if}
    <div class="acts">
      <button class="btn" type="button" onclick={onclose}>닫기</button>
      <button class="btn primary" type="button" disabled={busy || !chosen.length} onclick={run}>
        {chosen.length === all.length ? "모두 되돌리기" : `고른 ${chosen.length}개 되돌리기`}
      </button>
    </div>
  </div>
</div>

<style>
  .veil { position: fixed; inset: 0; z-index: 40; display: grid; place-items: center; background: color-mix(in srgb, var(--text-1) 35%, transparent); }
  .box { width: min(520px, 92vw); max-height: 80vh; display: flex; flex-direction: column; gap: 10px; background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-lg); padding: 18px 20px; }
  h2 { margin: 0; font-size: var(--fs-section); }
  p { margin: 0; color: var(--text-2); text-wrap: pretty; }
  .list { overflow-y: auto; display: flex; flex-direction: column; gap: 4px; }
  .f { display: flex; gap: 8px; align-items: center; cursor: pointer; }
  .f code { font: var(--fs-small)/1.4 "SF Mono", Menlo, monospace; overflow-wrap: anywhere; }
  .tag { font-size: var(--fs-tiny); font-weight: 600; border-radius: var(--r-xs); padding: 1px 6px; flex: none; }
  .tag.new { background: var(--accent-soft); color: var(--accent-text); }
  .tag.mod { background: var(--surface-hover); color: var(--text-2); }
  .tag.del { background: var(--surface-hover); color: var(--danger); }
  .acts { display: flex; justify-content: flex-end; gap: 8px; margin-top: 4px; }
  .btn { font-weight: 500; font-size: var(--fs-small); color: var(--text-1); background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-md); padding: 8px 12px; cursor: pointer; }
  .btn.primary { background: var(--primary); color: var(--text-on-primary); border-color: var(--primary); }
  .btn:disabled { opacity: .5; cursor: default; }
</style>
