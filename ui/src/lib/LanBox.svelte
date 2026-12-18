<script lang="ts">
  import More from "./More.svelte";
  import { t } from "../i18n/index.svelte";
  // 같은 와이파이로 보여 주기(이슈 142): 대화 폴더를 같은 네트워크의 휴대폰·컴퓨터에서 링크로 연다.
  // 켜기 전에 무엇이 보이고 무엇을 빼는지 보여 주고, 켠 뒤에는 링크·복사·끄기.
  import { api, errText, type LanPreview } from "../app";
  import { ui } from "./store.svelte";
  import { copyText } from "./clipboard";

  let { id, onclose }: { id: string; onclose: () => void } = $props();
  let pre = $state<LanPreview | null>(null);
  let busy = $state(false);
  const url = $derived(ui.lanLinks[id] ?? null);

  $effect(() => {
    api.lanGet(id).then((l) => setLink(l?.url ?? null)).catch(() => {});
    api.lanPreview(id)
      .then((p) => (pre = p))
      .catch((e) => {
        ui.say(errText(e), true);
        onclose();
      });
  });

  function setLink(u: string | null) {
    const next = { ...ui.lanLinks };
    if (u) next[id] = u;
    else delete next[id];
    ui.lanLinks = next;
  }

  async function start() {
    busy = true;
    try {
      setLink((await api.lanStart(id)).url);
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      busy = false;
    }
  }

  async function stop() {
    busy = true;
    try {
      await api.lanStop(id);
      setLink(null);
      ui.say(t("와이파이 링크를 껐어요."));
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      busy = false;
    }
  }
</script>

<!-- 켜기·끄기를 누르면 그 단추가 사라져 포커스가 창 밖으로 나간다. Esc 는 창 어디서든 받는다(이슈 269) -->
<svelte:window onkeydown={(e) => e.key === "Escape" && !e.defaultPrevented && onclose()} />

<div class="veil" role="presentation" onclick={onclose}>
  <div class="box" role="dialog" aria-modal="true" aria-label={t("같은 와이파이로 보여 주기")} tabindex="-1"
    onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.key === "Escape" && (e.preventDefault(), onclose())}>
    <h2>{t("같은 와이파이로 보여 주기")}</h2>
    {#if url}
      <p>{t("같은 와이파이의 휴대폰이나 다른 컴퓨터 브라우저에서 이 주소를 열어 주세요. 읽기만 돼요.")}</p>
      <code class="url">{url}</code>
      <p class="warn">{t("링크를 아는 사람은 같은 와이파이에서 볼 수 있어요. 다 보셨으면 꺼 주세요. 앱을 끄면 함께 꺼져요.")}</p>
      <div class="acts">
        <button class="btn" type="button" onclick={() => copyText(url, t("링크를 복사했어요."))}>{t("링크 복사")}</button>
        <button class="btn" type="button" disabled={busy} onclick={stop}>{t("끄기")}</button>
        <button class="btn primary" type="button" onclick={onclose}>{t("닫기")}</button>
      </div>
    {:else if !pre}
      <p>{t("폴더를 살펴보는 중이에요.")}</p>
    {:else}
      <p><More text={t("이 폴더의 파일 {n}개를 같은 와이파이의 휴대폰·컴퓨터에서 링크로 볼 수 있어요. 읽기만 되고, 켠 동안에만 열려요.", { n: pre.shown })} /></p>
      {#if pre.app}<p>{t("index.html 이 있어서 링크를 열면 그 페이지가 바로 떠요. 만든 앱을 휴대폰에서 써 볼 수 있어요.")}</p>{/if}
      {#if pre.sample.length}
        <ul class="list">{#each pre.sample as f (f)}<li><code>{f}</code></li>{/each}</ul>
      {/if}
      {#if pre.secret.length}
        <p class="warn">{t("비밀값이 들어 있을 것 같은 파일 {n}개는 보여 주지 않아요.", { n: pre.secret.length })}</p>
        <ul class="list">{#each pre.secret as f (f)}<li><code>{f}</code></li>{/each}</ul>
      {/if}
      <p class="warn">{t("링크를 아는 사람은 같은 와이파이에서 볼 수 있어요. 카페 같은 공용 와이파이에서는 켜지 마세요.")}</p>
      <div class="acts">
        <button class="btn" type="button" onclick={onclose}>{t("닫기")}</button>
        <button class="btn primary" type="button" disabled={busy || !pre.shown} onclick={start}>{busy ? t("켜는 중") : t("링크 켜기")}</button>
      </div>
    {/if}
  </div>
</div>

<style>
  .veil { position: fixed; inset: 0; z-index: 40; display: grid; place-items: center; background: color-mix(in srgb, var(--text-1) 35%, transparent); }
  .box { width: min(560px, 92vw); max-height: 82vh; overflow-y: auto; display: flex; flex-direction: column; gap: 10px; background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-lg); padding: 18px 20px; word-break: keep-all; }
  h2 { margin: 0; font-size: var(--fs-section); }
  p { margin: 0; color: var(--text-2); text-wrap: pretty; }
  .warn { color: var(--danger); font-size: var(--fs-small); }
  .list { margin: 0; padding-left: 18px; display: flex; flex-direction: column; gap: 2px; }
  .list code, .url { font: var(--fs-small)/1.4 "SF Mono", Menlo, monospace; overflow-wrap: anywhere; }
  .url { padding: 8px 10px; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg); color: var(--text-1); user-select: all; }
  .acts { display: flex; justify-content: flex-end; flex-wrap: wrap; gap: 8px; margin-top: 4px; }
  .btn { font-weight: 500; font-size: var(--fs-small); color: var(--text-1); background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-md); padding: 8px 12px; cursor: pointer; }
  .btn.primary { background: var(--primary); color: var(--text-on-primary); border-color: var(--primary); }
  .btn:disabled { opacity: .5; cursor: default; }
</style>
