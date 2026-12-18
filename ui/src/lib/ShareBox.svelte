<script lang="ts">
  import More from "./More.svelte";
  // 결과 공유: 대화 폴더에서 보낼 파일을 골라 zip 하나로 묶는다. 비밀값으로 보이는 파일은 기본으로 뺀다.
  import { api, errText, type Candidates } from "../app";
  import { ui } from "./store.svelte";
  import { t } from "../i18n/index.svelte";

  let { id, onclose }: { id: string; onclose: () => void } = $props();
  let list = $state<Candidates | null>(null);
  let picked = $state<Record<string, boolean>>({});
  let busy = $state(false);

  $effect(() => {
    api.shareList(id)
      .then((c) => {
        list = c;
        for (const f of c.files) picked[f.rel] = !f.secret;
      })
      .catch((e) => {
        ui.say(errText(e), true);
        onclose();
      });
  });

  const chosen = $derived(list ? list.files.filter((f) => picked[f.rel]).map((f) => f.rel) : []);

  function size(n: number) {
    if (n >= 1024 * 1024) return `${(n / 1024 / 1024).toFixed(1)}MB`;
    if (n >= 1024) return `${Math.round(n / 1024)}KB`;
    return `${n}B`;
  }

  async function save() {
    busy = true;
    try {
      const p = await api.shareZip(id, chosen);
      if (p) {
        ui.say(t("묶었어요: {path}", { path: p }));
        onclose();
      }
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      busy = false;
    }
  }
</script>

<div class="veil" role="presentation" onclick={onclose}>
  <div class="box" role="dialog" aria-modal="true" aria-label={t("결과 공유")} tabindex="-1"
    onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.key === "Escape" && onclose()}>
    <h2>{t("결과 공유")}</h2>
    {#if !list}
      <p>{t("폴더를 살펴보는 중이에요.")}</p>
    {:else if !list.files.length}
      <p>{t("보낼 파일이 없어요.")}</p>
    {:else}
      <p><More text={t("zip 파일 하나로 묶어요. 비밀값이 들어 있을 것 같은 파일은 빼 두었어요. 넣기 전에 내용을 꼭 확인해 주세요.")} /></p>
      {#if list.cut}<p class="warn">{t("파일이 많아 앞부분만 보여요.")}</p>{/if}
      {#if list.partial}<p class="warn">{t("파일이 커서 일부는 내용을 다 살펴보지 못했어요.")}</p>{/if}
      <div class="list">
        {#each list.files as f (f.rel)}
          <label class="f" class:secret={f.secret}>
            <input type="checkbox" bind:checked={picked[f.rel]} />
            <code>{f.rel}</code>
            <span class="size">{size(f.size)}</span>
            {#if f.secret}<span class="tag">{f.why === "content" ? t("비밀값이 보여요") : t("비밀값 파일 같아요")}</span>{/if}
          </label>
        {/each}
      </div>
    {/if}
    <div class="acts">
      <button class="btn" type="button" onclick={onclose}>{t("닫기")}</button>
      <button class="btn primary" type="button" disabled={busy || !chosen.length} onclick={save}>{t("{n}개 묶어 저장", { n: chosen.length })}</button>
    </div>
  </div>
</div>

<style>
  .veil { position: fixed; inset: 0; z-index: 40; display: grid; place-items: center; background: color-mix(in srgb, var(--text-1) 35%, transparent); }
  .box { width: min(600px, 92vw); max-height: 82vh; display: flex; flex-direction: column; gap: 10px; background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-lg); padding: 18px 20px; }
  h2 { margin: 0; font-size: var(--fs-section); }
  p { margin: 0; color: var(--text-2); text-wrap: pretty; }
  .warn { color: var(--danger); font-size: var(--fs-small); }
  .list { overflow-y: auto; display: flex; flex-direction: column; gap: 3px; }
  .f { display: flex; gap: 8px; align-items: center; cursor: pointer; padding: 3px 0; }
  .f code { flex: 1; min-width: 0; font: var(--fs-small)/1.4 "SF Mono", Menlo, monospace; overflow-wrap: anywhere; }
  .size { color: var(--text-3); font-size: var(--fs-tiny); flex: none; }
  .tag { font-size: var(--fs-tiny); font-weight: 600; color: var(--danger); flex: none; }
  .acts { display: flex; justify-content: flex-end; gap: 8px; margin-top: 4px; }
  .btn { font-weight: 500; font-size: var(--fs-small); color: var(--text-1); background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-md); padding: 8px 12px; cursor: pointer; }
  .btn.primary { background: var(--primary); color: var(--text-on-primary); border-color: var(--primary); }
  .btn:disabled { opacity: .5; cursor: default; }
</style>
