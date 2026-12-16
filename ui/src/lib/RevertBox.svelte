<script lang="ts">
  import { t, tk } from "../i18n/index.svelte";
  // 되돌리기: 마지막 변경에서 바뀐 파일을 고른다. 다 고르면 통째로, 일부면 그 파일만(F14). 파일마다 바뀐 내용을 펼쳐 볼 수 있다(이슈 206).
  import { api, errText, type Changes } from "../app";
  import { ui } from "./store.svelte";
  import DiffView from "./DiffView.svelte";

  let { id, onclose }: { id: string; onclose: () => void } = $props();
  let changes = $state<Changes | null>(null);
  let picked = $state<Record<string, boolean>>({});
  let busy = $state(false);
  /** 바뀐 내용을 펼친 파일(이슈 206) */
  let seeing = $state<Record<string, boolean>>({});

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
    if (changes?.added.includes(p)) return ["new", tk("새 파일")];
    if (changes?.modified.includes(p)) return ["mod", tk("바뀐 파일")];
    return ["del", tk("지운 파일")];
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

<div class="veil" role="presentation" onclick={() => !busy && onclose()}>
  <div class="box" role="dialog" aria-modal="true" aria-label={t("변경 되돌리기")} tabindex="-1"
    onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.key === "Escape" && !busy && onclose()}>
    <h2>{t("변경 되돌리기")}</h2>
    {#if !changes}
      <p>{t("바뀐 파일을 살펴보는 중이에요.")}</p>
    {:else if !all.length}
      <p>{t("되돌릴 변경이 없어요.")}</p>
    {:else}
      <p>{t("되돌릴 파일을 골라 주세요. 지금 내용은 지우지 않고 따로 보관해요.")}</p>
      <div class="list">
        {#each all as p (p)}
          {@const [k, label] = tag(p)}
          <div class="row">
            <label class="f"><input type="checkbox" bind:checked={picked[p]} /><span class="tag {k}">{t(label)}</span><code>{p}</code></label>
            <button class="see" type="button" aria-expanded={!!seeing[p]} aria-label={seeing[p] ? t("{path} 바뀐 내용 접기", { path: p }) : t("{path} 바뀐 내용 보기", { path: p })} onclick={() => (seeing[p] = !seeing[p])}>{seeing[p] ? t("접기") : t("바뀐 내용")}</button>
          </div>
          {#if seeing[p]}<div class="diff"><DiffView {id} path={p} /></div>{/if}
        {/each}
      </div>
    {/if}
    <div class="acts">
      <button class="btn" type="button" disabled={busy} onclick={onclose}>{t("닫기")}</button>
      <button class="btn primary" type="button" disabled={busy || !chosen.length} onclick={run}>
        {chosen.length === all.length ? t("모두 되돌리기") : t("고른 {n}개 되돌리기", { n: chosen.length })}
      </button>
    </div>
  </div>
</div>

<style>
  .veil { position: fixed; inset: 0; z-index: 40; display: grid; place-items: center; background: color-mix(in srgb, var(--text-1) 35%, transparent); }
  .box { width: min(640px, 92vw); max-height: 80vh; display: flex; flex-direction: column; gap: 10px; background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-lg); padding: 18px 20px; }
  h2 { margin: 0; font-size: var(--fs-section); }
  p { margin: 0; color: var(--text-2); text-wrap: pretty; }
  .list { overflow-y: auto; display: flex; flex-direction: column; gap: 4px; }
  .row { display: flex; gap: 8px; align-items: center; }
  .f { flex: 1; min-width: 0; display: flex; gap: 8px; align-items: center; cursor: pointer; }
  .see { flex: none; border: 0; background: none; color: var(--accent-text); font-size: var(--fs-small); cursor: pointer; padding: 2px 4px; border-radius: var(--r-sm); }
  .see:hover { background: var(--surface-hover); }
  .diff { padding: 2px 0 8px 24px; }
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
