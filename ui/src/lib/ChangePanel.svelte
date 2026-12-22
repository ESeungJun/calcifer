<script lang="ts">
  // 오른쪽 '이번 변경' 칸(이슈 431 시안 2.1 B안): 마지막 변경에서 바뀐 파일·그림·미리보기와 되돌리기를 한자리에.
  // 확인을 기다리는 동안에는 입력창 위에서 고르라고만 알린다(결정은 PlanDecide 한 곳에서).
  import { api, errText, type View } from "../app";
  import Thumb from "./Thumb.svelte";
  import { ui } from "./store.svelte";
  import { t } from "../i18n/index.svelte";

  let { id, last = null, undone = "", undonePart = false, waiting = false, canRevert = false, onchanges, onrevert }: {
    id: string;
    /** 이 대화의 마지막 변경 요약. 없으면 아직 바꾼 것이 없다 */
    last?: View | null;
    /** 그 변경을 되돌린 결과 글. 있으면 없어졌을 수 있는 파일의 미리보기·공유를 내놓지 않는다 */
    undone?: string;
    /** 일부 파일만 되돌림: 남은 파일의 미리보기·공유는 그대로 둔다 */
    undonePart?: boolean;
    waiting?: boolean;
    canRevert?: boolean;
    onchanges?: () => void;
    onrevert?: () => void;
  } = $props();

  const gone = $derived(!!undone && !undonePart);
  const pages = $derived(last?.files.filter((f) => f.page) ?? []);
  const images = $derived(last?.files.filter((f) => f.image) ?? []);

  function tag(kind: string) {
    return kind === "new" ? t("새 파일") : kind === "mod" ? t("바뀐 파일") : t("지운 파일");
  }

  async function openPage(path: string) {
    try {
      const note = await api.pagePreview(id, path);
      if (note) ui.say(note);
    } catch (e) {
      ui.say(errText(e), true);
    }
  }
</script>

<div class="cp">
  {#if waiting}
    <p class="state">{t("변경을 시작할지 입력창 위에서 골라 주세요.")}</p>
  {:else if last}
    {#if undone}<p class="state">{undone}</p>{/if}
    <p class="head">{last.head}</p>
    {#if last.changes.length}
      <ul class="list">
        {#each last.changes as c (c.path)}
          <li><span class="tag {c.tag}">{tag(c.tag)}</span><code>{c.path}</code></li>
        {/each}
        {#if last.more}<li class="more">{last.more}</li>{/if}
      </ul>
    {/if}
    {#if images.length && !gone}
      <div class="thumbs">{#each images as f (f.path)}<Thumb {id} file={f} size={120} />{/each}</div>
    {/if}
    <div class="acts">
      {#each gone ? [] : pages as f, k (f.path)}
        <button class="btn" class:primary={k === 0} type="button" onclick={() => openPage(f.path)}>{t("{name} 미리보기", { name: f.name })}</button>
      {/each}
      {#if canRevert && onchanges}<button class="btn" type="button" onclick={onchanges}>{t("바뀐 내용 보기")}</button>{/if}
      {#if canRevert && onrevert}<button class="btn" type="button" onclick={onrevert}>{t("변경 되돌리기")}</button>{/if}
    </div>
    {#if !gone}<button class="share" type="button" onclick={() => ui.share(id)}>{t("결과 공유")}</button>{/if}
  {:else}
    <p class="empty">{t("아직 바꾼 파일이 없어요. 변경이 끝나면 여기에서 바뀐 파일과 미리보기를 볼 수 있어요.")}</p>
  {/if}
</div>

<style>
  .cp { display: flex; flex-direction: column; gap: 10px; padding: 12px 14px; word-break: keep-all; }
  .state { margin: 0; color: var(--text-1); font-weight: 500; }
  .head { margin: 0; font-size: var(--fs-body); font-weight: 600; color: var(--text-1); text-wrap: pretty; }
  .list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 4px; }
  .list li { display: flex; align-items: baseline; gap: 8px; min-width: 0; }
  .list code { min-width: 5em; overflow-wrap: anywhere; font: var(--fs-small)/1.5 "SF Mono", Menlo, Consolas, monospace; color: var(--text-1); }
  .list .more { color: var(--text-3); }
  .tag { flex: none; font-size: var(--fs-tiny); font-weight: 600; border-radius: var(--r-xs); padding: 1px 6px; }
  .tag.new { background: var(--surface-selected); color: var(--text-1); }
  .tag.mod { background: var(--surface-hover); color: var(--text-2); }
  .tag.del { background: var(--surface-hover); color: var(--danger); }
  .thumbs { display: flex; gap: 8px; flex-wrap: wrap; }
  .acts { display: flex; flex-wrap: wrap; gap: 8px; }
  .share { align-self: flex-start; border: 0; background: none; padding: 4px 0; color: var(--text-2); font: inherit; font-size: var(--fs-small); text-decoration: underline; text-underline-offset: 3px; text-decoration-color: var(--border-strong); cursor: pointer; }
  .share:hover { color: var(--text-1); }
  .share:focus-visible { outline: 2px solid var(--focus); outline-offset: 2px; }
  .empty { margin: 0; color: var(--text-2); text-wrap: pretty; }
</style>
