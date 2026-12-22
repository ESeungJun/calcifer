<script lang="ts">
  import Caret from "./Caret.svelte";
  // 바뀐 내용 보기(이슈 206, 443): 마지막 변경에서 바뀐 파일과 파일마다 바뀐 곳. 읽기만 한다.
  import { api, errText, type Changes } from "../app";
  import DiffView from "./DiffView.svelte";
  import { ui } from "./store.svelte";
  import { t, tk } from "../i18n/index.svelte";

  let { id, onclose, onrevert, page }: {
    id: string; onclose: () => void; onrevert: () => void;
    /** 결과로 미리 볼 웹페이지 경로(있으면) */
    page?: string;
  } = $props();
  let changes = $state<Changes | null>(null);
  let open = $state<Record<string, boolean>>({});
  let counts = $state<Record<string, number | null>>({});
  let box: HTMLElement | undefined = $state();

  $effect(() => {
    api.revertPreview(id)
      .then((c) => {
        changes = c;
        // 몇 개 안 되면 눌러 보지 않아도 되게 다 펼친다. 새 파일은 전부 새 글이라 접어 둔다
        const touched = [...c.modified, ...c.removed];
        const few = touched.length + c.added.length <= 3;
        for (const p of touched.length && few ? touched : [...touched, ...c.added].slice(0, 1)) open[p] = true;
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

  function note(p: string) {
    if (changes?.added.includes(p)) return t(tk("새 파일"));
    if (changes?.removed.includes(p)) return t(tk("지운 파일"));
    return counts[p] ? t("{n}곳", { n: counts[p] }) : t(tk("바뀐 파일"));
  }

  async function preview() {
    try {
      const said = await api.pagePreview(id, page!);
      if (said) ui.say(said);
    } catch (e) {
      ui.say(errText(e), true);
    }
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
      <p>{t("파일 {n}개가 바뀌었어요.", { n: all.length })}</p>
      <div class="list">
        {#each all as p (p)}
          <section class="f">
            <button class="hd" type="button" aria-expanded={!!open[p]} onclick={() => (open[p] = !open[p])}>
              <span class="caret" aria-hidden="true"><Caret open={!!open[p]} /></span>
              <span class="name">{p}</span><span class="n">{note(p)}</span>
            </button>
            {#if open[p]}<div class="body"><DiffView {id} path={p} oncount={(n) => (counts[p] = n)} onpreview={page ? preview : undefined} /></div>{/if}
          </section>
        {/each}
      </div>
    {/if}
    <div class="acts">
      {#if all.length}<button class="btn" type="button" onclick={onrevert}>{t("변경 되돌리기")}</button>{/if}
      <button class="btn" type="button" onclick={onclose}>{t("닫기")}</button>
    </div>
  </div>
</div>

<style>
  .veil { position: fixed; inset: 0; z-index: 40; display: grid; place-items: center; background: color-mix(in srgb, var(--text-1) 35%, transparent); }
  .box { width: min(760px, 94vw); max-height: 86vh; display: flex; flex-direction: column; gap: 10px; background: var(--surface); border: 1px solid transparent; box-shadow: var(--shadow-card); border-radius: var(--r-lg); padding: 18px 20px; }
  .box:focus { outline: none; }
  h2 { margin: 0; font-size: var(--fs-section); }
  p { margin: 0; color: var(--text-2); text-wrap: pretty; word-break: keep-all; }
  .list { overflow-y: auto; display: flex; flex-direction: column; gap: 12px; min-height: 0; }
  .f { display: flex; flex-direction: column; gap: 6px; }
  .hd { display: flex; gap: 8px; align-items: center; border: 0; background: none; padding: 4px 2px; text-align: left; cursor: pointer; color: var(--text-1); border-radius: var(--r-sm); }
  .hd:hover { background: var(--surface-hover); }
  .caret { width: 10px; flex: none; display: inline-grid; place-items: center; color: var(--text-3); font-size: var(--fs-tiny); }
  .name { font-weight: 600; overflow-wrap: anywhere; min-width: 0; }
  .n { flex: none; font-size: var(--fs-small); color: var(--text-3); }
  .body { padding: 0 0 6px 18px; }
  .acts { display: flex; justify-content: flex-end; gap: 8px; margin-top: 4px; }
</style>
