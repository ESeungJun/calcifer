<script lang="ts">
  // 앞선 변경 시점으로 되돌리기(이슈 210): 그 변경과 그 뒤 변경을 모두 되돌린다. 파일을 고르지 않고 통째로만.
  // 지금 내용은 지우지 않고 따로 보관한다는 점은 마지막 변경 되돌리기(RevertBox)와 같다.
  import { api, errText, type Changes } from "../app";
  import { ui } from "./store.svelte";
  import { t } from "../i18n/index.svelte";

  let { id, msg, onclose }: { id: string; msg: number; onclose: () => void } = $props();
  let plan = $state<{ changes: Changes; undo: number } | null>(null);
  let busy = $state(false);

  $effect(() => {
    api.revertToPreview(id, msg)
      .then((p) => (plan = p))
      .catch((e) => {
        ui.say(errText(e), true);
        onclose();
      });
  });

  const back = $derived(plan ? [...plan.changes.modified, ...plan.changes.removed] : []);
  const away = $derived(plan ? plan.changes.added : []);

  async function run() {
    busy = true;
    try {
      ui.say(await api.revertTo(id, msg));
      onclose();
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      busy = false;
    }
  }
</script>

<div class="veil" role="presentation" onclick={() => !busy && onclose()}>
  <div class="box" role="dialog" aria-modal="true" aria-label={t("이 변경 전으로 되돌리기")} tabindex="-1"
    onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.key === "Escape" && !busy && onclose()}>
    <h2>{t("이 변경 전으로 되돌리기")}</h2>
    {#if !plan}
      <p>{t("바뀐 파일을 살펴보는 중이에요.")}</p>
    {:else}
      <p>
        {plan.undo > 1 ? t("이 변경과 그 뒤 변경까지 {n}개를 모두 되돌려요.", { n: plan.undo }) : t("이 변경을 되돌려요.")}
        {t("지금 내용은 지우지 않고 따로 보관해요.")}
      </p>
      {#if !back.length && !away.length}
        <p>{t("그때와 지금 파일이 같아서 바뀌는 파일은 없어요.")}</p>
      {/if}
      <div class="list">
        {#if back.length}
          <h3>{t("그때 내용으로 돌아가는 파일 ({n}개)", { n: back.length })}</h3>
          {#each back as p (p)}<code>{p}</code>{/each}
        {/if}
        {#if away.length}
          <h3>{t("그 뒤에 생겨 치워 둘 파일 ({n}개)", { n: away.length })}</h3>
          {#each away as p (p)}<code>{p}</code>{/each}
        {/if}
      </div>
    {/if}
    <div class="acts">
      <button class="btn" type="button" disabled={busy} onclick={onclose}>{t("닫기")}</button>
      <button class="btn primary" type="button" disabled={busy || !plan} onclick={run}>{t("되돌리기")}</button>
    </div>
  </div>
</div>

<style>
  .veil { position: fixed; inset: 0; z-index: 40; display: grid; place-items: center; background: color-mix(in srgb, var(--text-1) 35%, transparent); }
  .box { width: min(560px, 92vw); max-height: 80vh; display: flex; flex-direction: column; gap: 10px; background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-lg); padding: 18px 20px; }
  h2 { margin: 0; font-size: var(--fs-section); }
  h3 { margin: 6px 0 2px; font-size: var(--fs-small); font-weight: 600; color: var(--text-1); }
  p { margin: 0; color: var(--text-2); text-wrap: pretty; word-break: keep-all; }
  .list { overflow-y: auto; display: flex; flex-direction: column; gap: 2px; }
  .list code { font: var(--fs-small)/1.5 "SF Mono", Menlo, monospace; color: var(--text-2); overflow-wrap: anywhere; }
  .acts { display: flex; justify-content: flex-end; gap: 8px; margin-top: 4px; }
  .btn { font-weight: 500; font-size: var(--fs-small); color: var(--text-1); background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-md); padding: 8px 12px; cursor: pointer; }
  .btn.primary { background: var(--primary); color: var(--text-on-primary); border-color: var(--primary); }
  .btn:disabled { opacity: .5; cursor: default; }
</style>
