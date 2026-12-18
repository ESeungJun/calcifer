<script lang="ts">
  // 대화 상태 칸(이슈 300): AI 가 기억하는 대화(맥락)가 얼마나 찼는지와 이 대화에서 쓴 양(토큰·추정 비용·요청·단계).
  // 값은 대화 화면이 이미 읽은 것을 받는다(패널이 따로 다시 읽지 않음). 맥락 기준은 엔진 `run::context_used` 와 같다.
  import { tokens, type ChatStat } from "./turns";
  import { t } from "../i18n/index.svelte";

  let { stat, onsummary }: {
    stat: ChatStat | null;
    /** '요약하고 이어가기'(이슈 131). 일하는 중이거나 대화가 짧으면 없음 */
    onsummary?: () => void;
  } = $props();

  // 한도를 넘으면 100% 로 두고(앞부분이 잘림) 아래 안내가 그 뜻을 알린다
  const pct = $derived(stat && stat.limit ? Math.min(100, Math.round((stat.used / stat.limit) * 100)) : 0);
</script>

<div class="st">
  {#if !stat}
    <p class="hint">{t("대화를 불러오는 중이에요.")}</p>
  {:else}
    <!-- 한도를 모르는 예전 자료면 맥락 칸은 두지 않는다 -->
    {#if stat.limit > 0}
    <section aria-label={t("AI 가 기억하는 대화")}>
      <h4>{t("AI 가 기억하는 대화")}</h4>
      <div class="meter" role="meter" aria-label={t("AI 가 기억하는 대화")} aria-valuemin="0" aria-valuemax="100" aria-valuenow={pct}
        aria-valuetext={t("{pct}% 찼어요", { pct })}>
        <span class="fill" class:warn={stat.level === 1} class:over={stat.level === 2} style:width="{pct}%"></span>
      </div>
      <p class="num">{t("{pct}% 찼어요", { pct })}</p>
      <p class="hint">{t("요청마다 지난 대화의 끝 {n}자까지 AI 에게 함께 보내요. 넘으면 앞부분은 AI 가 못 봐요.", { n: stat.limit.toLocaleString() })}</p>
      {#if stat.level > 0}
        <p class="note" class:over={stat.level === 2}>{stat.level === 2
          ? t("앞부분을 AI 가 못 보고 있어요. 지금까지를 요약해 두면 그 요약부터 이어가요.")
          : t("대화가 길어지고 있어요. 지금까지를 요약해 두면 그 요약부터 이어가요.")}</p>
        {#if onsummary}<button class="btn wide" type="button" onclick={onsummary}>{t("요약하고 이어가기")}</button>{/if}
      {/if}
    </section>
    {/if}

    <section aria-label={t("이 대화에서 쓴 양")}>
      <h4>{t("이 대화에서 쓴 양")}</h4>
      <dl class="use">
        <div><dt>{t("토큰")}</dt><dd>{stat.tokens ? tokens(stat.tokens) : "-"}</dd></div>
        {#if stat.cost >= 0.01}<div><dt>{t("추정 비용")}</dt><dd>${stat.cost.toFixed(2)}</dd></div>{/if}
        <div><dt>{t("보낸 요청")}</dt><dd>{t("{n}번", { n: stat.asks })}</dd></div>
        <div><dt>{t("AI 가 일한 단계")}</dt><dd>{t("{n}개", { n: stat.stages })}</dd></div>
      </dl>
      <p class="hint">{t("단계마다 AI 서비스가 알려 준 양을 추가했어요. 비용은 서비스가 계산한 추정값이에요.")}</p>
    </section>
  {/if}
</div>

<style>
  .st { display: flex; flex-direction: column; gap: 16px; word-break: keep-all; }
  h4 { margin: 0 0 8px; font-size: var(--fs-small); color: var(--text-2); }
  .meter { height: 8px; border-radius: var(--r-md); background: var(--surface-hover); overflow: hidden; }
  .fill { display: block; height: 100%; background: var(--accent); border-radius: inherit; }
  .fill.warn { background: var(--accent-text); }
  .fill.over { background: var(--danger); }
  .num { margin: 6px 0 4px; color: var(--text-1); font-variant-numeric: tabular-nums; }
  .hint { margin: 0; color: var(--text-3); font-size: var(--fs-small); text-wrap: pretty; }
  .note { margin: 8px 0 6px; padding: 8px 10px; border-radius: var(--r-md); background: var(--accent-soft); color: var(--accent-text); text-wrap: pretty; }
  .note.over { background: var(--surface); border: 1px solid var(--danger); color: var(--text-1); }
  .use { margin: 0 0 8px; padding: 10px 12px; border-radius: var(--r-md); background: var(--surface); border: 1px solid var(--border); display: flex; flex-direction: column; gap: 4px; }
  .use div { display: flex; justify-content: space-between; gap: 8px; }
  .use dt { color: var(--text-2); }
  .use dd { margin: 0; color: var(--text-1); font-variant-numeric: tabular-nums; }
  .btn { font: inherit; font-size: var(--fs-small); color: var(--text-1); background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-md); padding: 6px 9px; cursor: pointer; }
  .btn:hover { background: var(--surface-hover); }
  .btn.wide { width: 100%; }
</style>
