<script lang="ts">
  // 맡겨 둔 다음 요청(이슈 208): 입력창 위에 줄로 보이고 뺄 수 있다.
  // 앞 일이 실패·중지되면 엔진이 대기열을 멈추고(held), 여기서 '지금 보내기'로 이어 간다.
  import { api, errText, type QueueView } from "../app";
  import { ui } from "./store.svelte";
  import { t } from "../i18n/index.svelte";

  let { id, queued, busy, onedit }: {
    id: string; queued: QueueView; busy: boolean;
    /** 꺼낸 요청을 입력창에 넣는다(이슈 259) */
    onedit?: (text: string, files: string[]) => void;
  } = $props();
  let working = $state(false);

  async function act(f: () => Promise<void>) {
    if (working) return;
    working = true;
    try {
      await f();
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      working = false;
    }
  }
</script>

<section class="qs" class:held={queued.held} aria-label={t("맡겨 둔 요청")}>
  <div class="hd">
    {#if queued.held}
      <span>{t("앞 요청이 끝나지 않아 맡겨 둔 요청을 보내지 않았어요.")}</span>
      <button class="btn" type="button" disabled={busy || working} onclick={() => act(() => api.queueResume(id))}>{t("지금 보내기")}</button>
    {:else}
      <span>{t("지금 일이 끝나면 차례로 보낼게요 ({n}개). 입력창이 비었을 때 ↑ 키로 마지막 요청을 다시 수정할 수 있어요.", { n: queued.items.length })}</span>
    {/if}
  </div>
  <ol>
    {#each queued.items as q, i}
      <li>
        <span class="tx" title={q.text}>{q.text}</span>
        {#if q.files}<span class="fs">{t("(첨부 {n}개)", { n: q.files })}</span>{/if}
        <button class="lk" type="button" aria-label={t("수정: {text}", { text: q.text })} title={t("입력창으로 꺼내 수정")} disabled={working}
          onclick={() => act(async () => { const got = await api.queueTake(id, i); onedit?.(got.text, got.files); })}>{t("수정")}</button>
        <button class="lk" type="button" aria-label={t("바로 보내기: {text}", { text: q.text })} title={busy ? t("지금 일을 멈추고 이 요청부터 보내요") : t("이 요청부터 보내요")} disabled={working}
          onclick={() => act(() => api.queueNow(id, i))}>{t("바로 보내기")}</button>
        <button class="x" type="button" aria-label={t("맡겨 둔 요청 삭제: {text}", { text: q.text })} title={t("삭제")} disabled={working}
          onclick={() => act(() => api.queueRemove(id, i))}>✕</button>
      </li>
    {/each}
  </ol>
</section>

<style>
  .qs {
    margin: 0 var(--gutter, 28px) 8px; padding: 8px 12px; border: 1px solid var(--border); border-radius: var(--r-lg);
    background: var(--surface); font-size: var(--fs-small); display: flex; flex-direction: column; gap: 6px;
  }
  .qs.held { border-color: var(--danger); }
  .lk { flex: none; background: none; border: 0; padding: 0 2px; color: var(--accent-text); font: inherit; cursor: pointer; }
  .lk:disabled { color: var(--text-3); cursor: default; }
  .hd { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; color: var(--text-2); word-break: keep-all; }
  .hd span { flex: 1; min-width: 12em; }
  .held .hd span { color: var(--danger-text); }
  ol { margin: 0; padding: 0; list-style: none; display: flex; flex-direction: column; gap: 2px; }
  li { display: flex; align-items: center; gap: 6px; min-width: 0; color: var(--text-1); }
  li::before { content: "↳"; color: var(--text-3); flex: none; }
  .tx { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .fs { flex: none; color: var(--text-3); }
  .x { flex: none; border: 0; background: none; color: var(--text-3); cursor: pointer; width: 24px; height: 24px; border-radius: var(--r-sm); }
  .x:hover { background: var(--surface-hover); color: var(--text-1); }
  .btn { font-weight: 500; font-size: var(--fs-small); color: var(--text-1); background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-md); padding: 6px 10px; cursor: pointer; flex: none; }
  .btn:disabled { opacity: .5; cursor: default; }
</style>
