<script lang="ts">
  // 일하는 동안 보이는 것(이슈 483): 네 단계 중 지금 자리, 지금 하는 일을 쉬운 말로, 방금 한 일 몇 줄
  import type { Live } from "../app";
  import Buddy from "./Buddy.svelte";
  import { aside, doing, recent } from "./doing";
  import Icon from "./Icon.svelte";
  import StatusIcon from "./StatusIcon.svelte";
  import { ui } from "./store.svelte";
  import { seconds, stageName, type Stage } from "./turns";
  import { t } from "../i18n/index.svelte";

  let { live, now, logs = [] }: { live: Live; now: number; logs?: Stage[] } = $props();

  /** 다른 AI 가 점검하면 그 이름까지(이슈 482) */
  // i18n-ok: 엔진 단계 이름과 비교
  const nameOf = (stage: string) => (stage === "보안 검토" && live.checker ? t("안전 점검({ai})", { ai: live.checker }) : stageName(stage));
  /** 단계 이름들. 계획은 이미 확인까지 받았으므로 늘 끝난 것으로 맨 앞에 둔다. 엔진의 첫 단계 '설계'는 만들 준비라
   *  '계획'이 다시 도는 것처럼 보이지 않게 '만들기'에 넣어 보인다. 이름을 다 모르면(예전 자료) 숫자로만 */
  const names = $derived(live.steps > 0 && live.plan.length === live.steps ? live.plan.map(nameOf) : []);
  const plan = $derived(t("계획"));
  const steps = $derived(names.length && names[0] !== plan ? [plan, ...names] : names);
  const at = $derived(names.length && names[0] !== plan ? live.step : Math.max(1, live.step - 1));
  /** 지나온 단계가 정말 끝났는지. 앞에서 실패하면 뒤 단계는 건너뛰어 기록이 없다 */
  const bad = $derived(logs.some((x) => x.log?.failed));
  function stateOf(name: string): "done" | "failed" | "stopped" | "skipped" {
    const run = logs.findLast((x) => x.log && stageName(x.log.stage) === name);
    const log = run?.log;
    return log?.failed ? (run?.stopped ? "stopped" : "failed") : bad && !log && name !== plan ? "skipped" : "done";
  }
  /** 아직 아무 활동이 없을 때의 한 줄 */
  const opening = $derived(
    live.steps
      ? live.stage === "설계" ? t("만들 준비 중") : t("{stage} 시작 중", { stage: nameOf(live.stage) }) // i18n-ok: 엔진 단계 이름과 비교
      : live.stage && live.stage !== "요청 확인" ? live.stage : t("요청을 살펴보는 중"), // i18n-ok: 엔진 단계 이름과 비교
  );
  const act = $derived(live.activities.at(-1));
  const extra = $derived(act ? aside(act) : null);
  /** 아직 일하는 하위 에이전트(이슈 132) */
  const agents = $derived(live.activities.filter((a) => a.kind === "에이전트" && !a.done)); // i18n-ok: 엔진이 보내는 작업 종류와 비교
  /** 도우미가 일하는 동안은 제목과 목록이 말하므로 '한 일'에는 끝난 도우미 줄도 넣지 않는다 */
  const others = $derived(agents.length ? live.activities.filter((a, i, all) => i === all.length - 1 || a.kind !== "에이전트") : live.activities); // i18n-ok: 위와 같음
  const past = $derived(recent(others));
  const time = $derived(seconds(Math.max(0, Math.round(now - live.started))));
</script>

<div class="progress" class:card={live.steps > 0}>
  {#if live.steps > 0}
    <div class="top">
      {#if steps.length}
        <ol role="list" aria-label={t("진행 단계")}>
          {#each steps as s, i (i)}
            {@const st = i < at ? stateOf(s) : null}
            <li class={st} class:now={i === at} aria-current={i === at ? "step" : undefined}>
              <span class="dot" aria-hidden="true">{#if st === "done"}<Icon name="check" size={11} />{:else if st === "failed"}!{/if}</span><span class="nm">{s}</span>
              {#if st}<span class="sr">{st === "done" ? t("(완료)") : st === "failed" ? t("(실패)") : st === "stopped" ? t("(멈춤)") : t("(건너뜀)")}</span>{/if}
            </li>
          {/each}
        </ol>
      {:else}
        <span class="count">{t("{step}/{steps} {stage} 중", { step: live.step, steps: live.steps, stage: nameOf(live.stage) })}</span>
      {/if}
      <span class="time" aria-hidden="true">{time}</span>
    </div>
  {/if}
  <div class="line" role="status">
    <span class="ic">{#if ui.prefs.buddy ?? true}<Buddy status={live.status} />{:else}<StatusIcon status={live.status} />{/if}</span>
    {#if live.status === "queued"}
      <span>{t("같은 폴더를 쓰는 다른 대화가 끝나면 시작해요")}</span>
    {:else}
      <b>{live.asking ? t("{ai} 에게 의견을 묻는 중", { ai: live.asking }) : agents.length ? t("도우미 {n}명이 작업 중", { n: agents.length }) : act ? doing(act) : opening}</b>
      {#if !live.steps}<span class="time" aria-hidden="true">{time}</span>{/if}
    {/if}
  </div>
  {#if live.status === "running" && (extra || past.length || agents.length)}
    <div class="under">
      {#if extra}<p class="one">{#if extra.code}<code>{extra.text}</code>{:else}{extra.text}{/if}</p>{/if}
      {#if agents.length}
        <!-- 일을 나눠 맡은 하위 에이전트 중 아직 일하는 것(이슈 132) -->
        <div class="agents">
          <ul role="list">{#each agents as a, i (i)}<li>{a.detail || t("도우미")}</li>{/each}</ul>
        </div>
      {/if}
      {#if past.length}<ul class="past" role="list" aria-label={t("방금 한 일")}>{#each past as p, i (i)}<li>{p}</li>{/each}</ul>{/if}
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
  .failed .dot { border-color: var(--danger); color: var(--danger-text); font-size: var(--fs-tiny); font-weight: 700; line-height: 1; }
  .skipped .nm { text-decoration: line-through; }
  /* 주황은 '내 확인이 필요해요'에만 쓰므로(이슈 431) 지금 자리는 진한 무채색으로 */
  .now .dot { border-color: var(--text-1); }
  .now .dot::after { content: ""; width: 8px; height: 8px; border-radius: 50%; background: var(--text-1); }
  .time { margin-left: auto; flex: none; color: var(--text-3); font-variant-numeric: tabular-nums; }
  .line .time { margin-left: 4px; }
  /* 단계 점과 같은 폭의 칸에 두어, 아래 '방금 한 일'까지 글자 시작이 한 줄로 맞는다 */
  .line { display: flex; align-items: center; gap: 7px; min-height: 26px; }
  .ic { flex: none; display: grid; place-items: center; width: 18px; height: 18px; }
  .line b { min-width: 0; color: var(--text-1); font-size: var(--fs-body); font-weight: 500; overflow-wrap: anywhere; }
  .under { display: flex; flex-direction: column; gap: 6px; margin-left: 25px; color: var(--text-3); }
  .one { margin: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  code { font: var(--fs-tiny)/1.5 "SF Mono", Menlo, Consolas, monospace; }
  .under ul { margin: 0; padding: 0; list-style: none; display: flex; flex-direction: column; gap: 3px; }
  .under li { overflow-wrap: anywhere; }
  .agents { color: var(--text-2); }
  .agents ul { margin: 0; padding-left: 10px; border-left: 1px solid var(--border-strong); }
  @media (forced-colors: active) { .now .dot::after, .done .dot { background: Highlight; forced-color-adjust: none; } }
</style>
