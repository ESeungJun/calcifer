<script lang="ts">
  import More from "./More.svelte";
  // 여러 안 받기(이슈 144): 같은 요청을 폴더 사본 여러 개에서 동시에 돌려 안을 비교한다.
  // 원래 폴더는 그대로 두고, 마음에 드는 안의 바뀐 것만 나중에 넣는다.
  import { api, errText, type ServiceId } from "../app";
  import { ui } from "./store.svelte";
  import { t } from "../i18n/index.svelte";

  let {
    id,
    text: start,
    meta,
    onclose,
  }: {
    id: string;
    text: string;
    meta: { service: ServiceId; model: string | null; label: string; effort: string };
    onclose: () => void;
  } = $props();
  // svelte-ignore state_referenced_locally
  let text = $state(start);
  let count = $state(2);
  let busy = $state(false);

  async function go(e: SubmitEvent) {
    e.preventDefault();
    busy = true;
    try {
      const ids = await api.workspaceStart({
        id,
        count,
        text,
        service: meta.service,
        model: meta.model,
        model_label: meta.label,
        effort: meta.effort,
      });
      await ui.refresh();
      for (const n of ids) ui.open(n);
      if (ids[0]) ui.open(ids[0]);
      ui.say(t("안 {n}개를 따로 된 공간에서 만들기 시작했어요. 끝나면 마음에 드는 안을 원래 폴더에 넣어 주세요.", { n: ids.length }));
      onclose();
    } catch (err) {
      ui.say(errText(err), true);
    } finally {
      busy = false;
    }
  }
</script>

<div class="veil" role="presentation" onclick={() => !busy && onclose()}>
  <div class="box" role="dialog" aria-modal="true" aria-label={t("여러 안 받기")} tabindex="-1"
    onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.key === "Escape" && !busy && onclose()}>
    <h2>{t("여러 안 받기")}</h2>
    <p><More text={t("같은 요청을 폴더 사본 여러 개에서 동시에 맡겨요. 원래 폴더는 그대로 두고, 안마다 대화가 따로 열려요. 비교해 보고 마음에 드는 안만 원래 폴더에 넣으면 돼요.")} /></p>
    <p class="sub"><More text={t("폴더를 안 수만큼 홈의 'Calcifer 작업 공간' 폴더에 복사해서 디스크를 그만큼 더 써요. 너무 큰 폴더(파일 5,000개·200MB 넘음)는 복사하지 않아요.")} /></p>
    <form class="form" onsubmit={go}>
      <textarea bind:value={text} rows="3" placeholder={t("예: 소개 페이지를 더 따뜻한 말투로 바꿔 줘")} aria-label={t("맡길 일")}></textarea>
      <fieldset class="row">
        <legend>{t("몇 개를 받을까요?")}</legend>
        {#each [2, 3] as n (n)}
          <label class="pick"><input type="radio" name="count" value={n} bind:group={count} /> {t("{n}개", { n })}</label>
        {/each}
      </fieldset>
      <div class="acts">
        <button class="btn" type="button" onclick={onclose} disabled={busy}>{t("닫기")}</button>
        <button class="btn primary" type="submit" disabled={busy || !text.trim()}>{busy ? t("사본 만드는 중…") : t("안 {n}개 받기", { n: count })}</button>
      </div>
    </form>
  </div>
</div>

<style>
  .veil { position: fixed; inset: 0; z-index: 40; display: grid; place-items: center; background: color-mix(in srgb, var(--text-1) 35%, transparent); }
  .box { width: min(560px, 92vw); max-height: 82vh; overflow-y: auto; display: flex; flex-direction: column; gap: 10px; background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-lg); padding: 18px 20px; word-break: keep-all; }
  h2 { margin: 0; font-size: var(--fs-section); }
  p { margin: 0; color: var(--text-2); text-wrap: pretty; }
  .sub { font-size: var(--fs-small); color: var(--text-3); }
  .form { display: flex; flex-direction: column; gap: 8px; }
  textarea { font: inherit; font-size: var(--fs-small); color: var(--text-1); background: var(--bg); border: 1px solid var(--border); border-radius: var(--r-md); padding: 7px 9px; resize: vertical; }
  .row { display: flex; gap: 14px; flex-wrap: wrap; border: 0; padding: 0; margin: 0; font-size: var(--fs-small); }
  legend { color: var(--text-2); margin-bottom: 4px; }
  .pick { display: flex; gap: 4px; align-items: center; }
  .acts { display: flex; justify-content: flex-end; gap: 8px; }
  .btn { font-weight: 500; font-size: var(--fs-small); color: var(--text-1); background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-md); padding: 7px 11px; cursor: pointer; flex: none; }
  .btn.primary { background: var(--primary); color: var(--text-on-primary); border-color: var(--primary); }
  .btn:disabled { opacity: .5; cursor: default; }
</style>
