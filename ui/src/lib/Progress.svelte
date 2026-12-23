<script lang="ts">
  // 일하는 동안 보이는 것(이슈 483): 네 단계 중 지금 자리, 지금 하는 일을 쉬운 말로, 방금 한 일 몇 줄
  import type { Live } from "../app";
  import Buddy from "./Buddy.svelte";
  import { aside, doing, recent } from "./doing";
  import Icon from "./Icon.svelte";
  import StatusIcon from "./StatusIcon.svelte";
  import { ui } from "./store.svelte";
  import { seconds, stageName } from "./turns";
  import { t } from "../i18n/index.svelte";

  let { live, now }: { live: Live; now: number } = $props();

  /** 단계 이름들. 계획은 이미 끝나 확인까지 받았으므로 맨 앞에 끝난 것으로 둔다. 이름을 다 모르면(예전 자료) 숫자로만 */
  const names = $derived(live.steps > 0 && live.plan.length === live.steps ? live.plan.map(stageName) : []);
  const plan = $derived(t("계획"));
  const steps = $derived(names.length && names[0] !== plan ? [plan, ...names] : names);
  const at = $derived(names.length && names[0] !== plan ? live.step : live.step - 1);
  const act = $derived(live.activities.at(-1));
  const extra = $derived(act ? aside(act) : null);
  /** 아직 일하는 하위 에이전트(이슈 132) */
  const agents = $derived(live.activities.filter((a) => a.kind === "에이전트" && !a.done)); // i18n-ok: 엔진이 보내는 작업 종류와 비교
  /** 아직 일하는 도우미는 따로 보이므로 '한 일'에서 뺀다 */
  const past = $derived(recent(live.activities.filter((a, i, all) => i === all.length - 1 || !agents.includes(a))));
  const time = $derived(seconds(Math.max(0, Math.round(now - live.started))));
</script>

<div class="progress" class:card={live.steps > 0}>
  {#if live.steps > 0}
    <div class="top">
      {#if steps.length}
        <ol aria-label={t("진행 단계")}>
          {#each steps as s, i (i)}
            <li class:done={i < at} class:now={i === at} aria-current={i === at ? "step" : undefined}>
              <span class="dot" aria-hidden="true">{#if i < at}<Icon name="check" size={11} />{/if}</span><span class="nm">{s}</span>
              {#if i < at}<span class="sr">{t("(끝남)")}</span>{/if}
            </li>
          {/each}
        </ol>
      {:else}
        <span class="count">{t("{step}/{steps} {stage} 중", { step: live.step, steps: live.steps, stage: stageName(live.stage) })}</span>
      {/if}
      <span class="time" aria-hidden="true">{time}</span>
    </div>
  {/if}
  <div class="line" role="status">
    {#if ui.prefs.buddy ?? true}<Buddy status={live.status} />{:else}<StatusIcon status={live.status} />{/if}
    {#if live.status === "queued"}
      <span>{t("같은 폴더를 쓰는 다른 대화가 끝나면 시작해요")}</span>
    {:else}
      <b>{act ? doing(act) : live.steps ? t("{stage} 시작 중", { stage: stageName(live.stage) }) : t("요청을 살펴보는 중")}</b>
      {#if !live.steps}<span class="time" aria-hidden="true">{time}</span>{/if}
    {/if}
  </div>
  {#if live.status === "running" && (extra || past.length || agents.length)}
    <div class="under">
      {#if extra}<p class="one">{#if extra.code}<code>{extra.text}</code>{:else}{extra.text}{/if}</p>{/if}
      {#if agents.length}
        <!-- 일을 나눠 맡은 하위 에이전트 중 아직 일하는 것(이슈 132) -->
        <div class="agents">
          <span>{t("일하는 도우미 {n}", { n: agents.length })}</span>
          <ul>{#each agents as a, i (i)}<li>{a.detail || t("도우미")}</li>{/each}</ul>
        </div>
      {/if}
      {#if past.length}<ul class="past" aria-label={t("방금 한 일")}>{#each past as p, i (i)}<li>{p}</li>{/each}</ul>{/if}
    </div>
  {/if}
</div>

<style>
  .progress { display: flex; flex-direction: column; gap: 6px; font-size: var(--fs-small); color: var(--text-2); word-break: keep-all; }
  .card { gap: 10px; padding: 14px 16px; border-radius: var(--r-lg); background: var(--surface); box-shadow: var(--shadow-card); }
  .top { display: flex; align-items: flex-start; gap: 12px; }
  ol { display: flex; flex-wrap: wrap; gap: 6px 0; margin: 0; padding: 0; list-style: none; }
  ol li { display: flex; align-items: center; gap: 7px; color: var(--text-3); white-space: nowrap; }
  /* 단계 사이 선. 줄이 바뀌면 뒤따르지 않게 앞 단계에 붙인다 */
  ol li:not(:last-child)::after { content: ""; width: 22px; height: 1.5px; margin: 0 8px 0 1px; background: var(--border-strong); }
  ol li.done { color: var(--text-2); }
  ol li.now { color: var(--text-1); font-weight: 600; }
  .dot { flex: none; display: grid; place-items: center; width: 18px; height: 18px; border: 1.5px solid var(--border-strong); border-radius: 50%; }
  .done .dot { border-color: var(--success); background: var(--success); color: var(--surface); }
  .dot :global(svg) { stroke-width: 3; }
  /* 주황은 '내 확인이 필요해요'에만 쓰므로(이슈 431) 지금 자리는 진한 무채색으로 */
  .now .dot { border-color: var(--text-1); }
  .now .dot::after { content: ""; width: 8px; height: 8px; border-radius: 50%; background: var(--text-1); }
  .time { margin-left: auto; flex: none; color: var(--text-3); font-variant-numeric: tabular-nums; }
  .line .time { margin-left: 4px; }
  .line { display: flex; align-items: center; gap: 8px; min-height: 26px; }
  .line b { min-width: 0; color: var(--text-1); font-size: var(--fs-body); font-weight: 500; overflow-wrap: anywhere; }
  .under { display: flex; flex-direction: column; gap: 6px; margin-left: 34px; color: var(--text-3); }
  .one { margin: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  code { font: var(--fs-tiny)/1.5 "SF Mono", Menlo, Consolas, monospace; }
  .under ul { margin: 0; padding: 0; list-style: none; display: flex; flex-direction: column; gap: 3px; }
  .under li { overflow-wrap: anywhere; }
  .agents { color: var(--text-2); }
  .agents ul { margin: 3px 0 0; padding-left: 10px; border-left: 1px solid var(--border-strong); }
  @media (forced-colors: active) { .now .dot::after, .done .dot { background: Highlight; forced-color-adjust: none; } }
</style>
