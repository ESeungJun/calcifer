<script lang="ts">
  import More from "./More.svelte";
  // 쓰던 도구의 대화 가져오기(이슈 160): 이 폴더에서 Claude Code·Codex 로 나눈 대화를 골라 새 대화로 가져온다.
  import { api, errText, type ImportFound } from "../app";
  import { ui } from "./store.svelte";
  import { t } from "../i18n/index.svelte";

  let { id, onclose }: { id: string; onclose: () => void } = $props();
  let found = $state<ImportFound[] | null>(null);
  let busy = $state("");

  $effect(() => {
    api.importList(id).then((f) => (found = f)).catch((e) => {
      found = [];
      ui.say(errText(e), true);
    });
  });

  function day(sec: number) {
    if (!sec) return "";
    const d = new Date(sec * 1000);
    return t("{y}년 {m}월 {d}일", { y: d.getFullYear(), m: d.getMonth() + 1, d: d.getDate() });
  }

  async function take(f: ImportFound) {
    busy = f.key;
    try {
      const next = await api.importChat(id, f.tool, f.key);
      await ui.refresh();
      ui.open(next);
      ui.say(t("가져왔어요. 이어서 물어보면 지난 대화를 바탕으로 답해요."));
      onclose();
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      busy = "";
    }
  }
</script>

<div class="veil" role="presentation" onclick={() => !busy && onclose()}>
  <div class="box" role="dialog" aria-modal="true" aria-label={t("쓰던 도구의 대화 가져오기")} tabindex="-1"
    onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.key === "Escape" && !busy && onclose()}>
    <h2>{t("쓰던 도구의 대화 가져오기")}</h2>
    <p><More text={t("이 폴더에서 Claude Code·Codex 로 나눈 대화를 새 대화로 가져와요. 주고받은 글만 가져오고, 도구 실행 기록은 빼요. 원래 기록은 그대로 둬요.")} /></p>
    {#if found === null}
      <p class="sub">{t("이 컴퓨터의 기록을 찾는 중이에요…")}</p>
    {:else if !found.length}
      <p class="sub">{t("이 폴더에서 쓰던 대화를 찾지 못했어요. 다른 폴더에서 썼다면 그 폴더의 대화에서 열어 주세요.")}</p>
    {:else}
      <div class="list">
        {#each found as f (f.tool + f.key)}
          <div class="item">
            <div class="txt">
              <b>{f.title || t("(제목 없음)")}</b>
              <small>{t("{tool} ({day}, 요청 {n}개)", { tool: f.tool, day: day(f.when), n: f.asks })}</small>
            </div>
            <button class="btn" type="button" disabled={!!busy} onclick={() => take(f)}>{busy === f.key ? t("가져오는 중…") : t("가져오기")}</button>
          </div>
        {/each}
      </div>
    {/if}
    <div class="acts"><button class="btn" type="button" onclick={onclose} disabled={!!busy}>{t("닫기")}</button></div>
  </div>
</div>

<style>
  .veil { position: fixed; inset: 0; z-index: 40; display: grid; place-items: center; background: color-mix(in srgb, var(--text-1) 35%, transparent); }
  .box { width: min(600px, 92vw); max-height: 82vh; overflow-y: auto; display: flex; flex-direction: column; gap: 10px; background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-lg); padding: 18px 20px; word-break: keep-all; }
  h2 { margin: 0; font-size: var(--fs-section); }
  p { margin: 0; color: var(--text-2); text-wrap: pretty; }
  .sub { font-size: var(--fs-small); color: var(--text-3); }
  .list { display: flex; flex-direction: column; gap: 6px; }
  .item { display: flex; gap: 8px; align-items: center; border: 1px solid var(--border); border-radius: var(--r-md); padding: 8px 10px; }
  .item .txt { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .item b { font-weight: 500; overflow-wrap: anywhere; }
  .item small { color: var(--text-3); font-size: var(--fs-tiny); }
  .acts { display: flex; justify-content: flex-end; }
  .btn { font-weight: 500; font-size: var(--fs-small); color: var(--text-1); background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-md); padding: 7px 11px; cursor: pointer; flex: none; }
  .btn:disabled { opacity: .5; cursor: default; }
</style>
