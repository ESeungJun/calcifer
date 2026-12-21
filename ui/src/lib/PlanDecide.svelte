<script lang="ts">
  // 변경 계획 확인(이슈 431 시안 2.1 B안): 입력창 바로 위 한 자리에서 정한다.
  // 허락 체크 상자·토글 없이, 무엇까지 할지를 번호 선택지 하나로 고른다(사용자: 토글이 애매한 UX).
  // 선택지 이름은 계획에 지울 파일·명령이 있는지에 따라 바뀐다.
  import { api, errText, type Live, type ServiceKind, type View } from "../app";
  import DecideBox, { type Option } from "./DecideBox.svelte";
  import Icon from "./Icon.svelte";
  import More from "./More.svelte";
  import StatusIcon from "./StatusIcon.svelte";
  import { ui } from "./store.svelte";
  import { stageName } from "./turns";
  import { t } from "../i18n/index.svelte";

  let { id, plan, live, folderName, service = "claude", onwrite }: {
    id: string; plan: View; live: Live; folderName: string; service?: ServiceKind;
    /** '다르게 해 달라고 하기': 그대로 둔 뒤 입력창으로 */
    onwrite?: () => void;
  } = $props();

  /** 변경 전 사본이 없으면(live.note) 지우지 않는다(이슈 140) */
  const dels = $derived(live.note ? [] : (plan.deletes ?? []));
  /** Gemini CLI 는 명령을 돌리지 않는다(이슈 150) */
  const runs = $derived(service === "gemini" ? [] : (plan.runs ?? []));
  let answering = $state<boolean | null>(null);

  async function answer(yes: boolean, del: boolean, run: boolean) {
    if (answering !== null) return; // 두 번 눌러 두 번 보내지 않게
    answering = yes;
    try {
      await api.confirm(id, yes, yes && del, yes && run);
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      answering = null;
    }
  }

  type Pick = { opt: Option; go: () => unknown };
  const picks = $derived.by((): Pick[] => {
    const d = dels.length > 0;
    const r = runs.length > 0;
    const busy = answering === true ? t("시작 중") : null;
    const keep: Pick = { opt: { label: t("그대로 두기"), desc: t("아무 파일도 바꾸지 않아요.") }, go: () => answer(false, false, false) };
    if (!d && !r) {
      return [{ opt: { label: busy ?? t("변경 시작"), desc: t("계획대로 파일을 바꿔요."), primary: true }, go: () => answer(true, false, false) }, keep];
    }
    const all = d && r ? t("계획대로 시작") : d ? t("지우기까지 하고 시작") : t("명령까지 실행하고 시작");
    const allDesc = d && r
      ? t("파일 {files} 지우기와 명령 {cmds} 실행까지 해요.", { files: t("{n}개", { n: dels.length }), cmds: t("{n}개", { n: runs.length }) })
      : d ? t("파일 {n}개를 지워요. 되돌리기로 살릴 수 있어요.", { n: dels.length }) : t("명령 {n}개를 실행해요.", { n: runs.length });
    const onlyDesc = d && r ? t("지우기·명령은 건너뛰어요.") : d ? t("지우지 않고 남겨 둬요.") : t("명령은 건너뛰어요.");
    return [
      { opt: { label: busy ?? all, desc: allDesc, primary: true }, go: () => answer(true, d, r) },
      { opt: { label: t("파일만 바꾸고 시작"), desc: onlyDesc }, go: () => answer(true, false, false) },
      keep,
    ];
  });
  const keepAt = $derived(picks.findIndex((p) => p.opt.label === t("그대로 두기")));
</script>

<section class="dock" aria-label={t("변경 계획 확인")}>
  <DecideBox title={t("이대로 바꿀까요?")} cancel={keepAt} disabled={answering !== null}
    options={picks.map((p) => p.opt)} onpick={(k) => picks[k]?.go()}>
    {#snippet footer()}
      <button class="other" type="button" disabled={answering !== null} onclick={() => answer(false, false, false).then(() => onwrite?.())}>{t("다르게 해 달라고 하기")}</button>
    {/snippet}
    {#snippet body()}
      <div class="body">
        <p class="sum"><StatusIcon status="waiting" />{t("위 계획대로 '{folder}' 폴더의 파일을 바꿔요.", { folder: folderName })}</p>
        {#if dels.length || runs.length}
          <ul class="plan">
            {#each dels.slice(0, 5) as d (d)}
              <li class="del"><Icon name="trash" size={14} /><span class="n">{d}</span><span class="k">{t("지울 파일")}</span></li>
            {/each}
            {#if dels.length > 5}<li class="more">{t("지울 파일 {n}개 더", { n: dels.length - 5 })}</li>{/if}
            {#each runs as r (r.cmd)}
              <li class="run"><Icon name="terminal" size={14} /><span class="n"><span class="why">{r.why || t("무엇을 하는지 설명이 없어요. 모르면 '파일만 바꾸고 시작'을 골라 주세요.")}</span><code>{r.cmd}</code></span></li>
            {/each}
          </ul>
        {/if}
        <div class="hint">
          {#if runs.length}
            {#if service === "codex"}
              <More text={t("Codex 는 명령을 하나하나 막지 못해요(실행해도 된다고 AI 에게 전하기만 하고, 인터넷이 막혀 설치는 Claude Code 에서만 돼요). 이 폴더 밖 파일도 바꾸지 못해요.")} />
            {:else}
              <More text={t("명령까지 실행하면 AI 가 만든 것을 직접 돌려 보며 확인해요(이 폴더 밖 파일은 못 바꾸고, 인터넷은 쓸 수 있어요). 목록에 없는 명령은 막고, 명령을 돌리는 동안에는 연결한 도구를 쓰지 않아요.")} />
            {/if}
          {/if}
          {#if plan.deletes?.length && live.note}<p>{t("변경 전 사본이 없어서 이번에는 파일을 지우지 않아요. 필요하면 끝난 뒤 직접 지워 주세요.")}</p>{/if}
          {#if plan.runs?.length && service === "gemini"}<p>{t("Gemini CLI 에서는 명령을 실행하지 않아요. 파일만 바꿔요. 명령까지 돌리려면 Claude Code 나 Codex 를 골라 주세요.")}</p>{/if}
          {#if plan.runs_dropped}<p>{t("계획에 있던 명령 {n}개는 안전을 위해 실행하지 않아요(지우기·전역 설치·서버 띄우기·이어 붙인 명령 등).", { n: plan.runs_dropped })}</p>{/if}
          {#if ui.prefs.confirm === "trust" && (dels.length || runs.length)}<p>{dels.length && runs.length ? t("믿고 맡기기여도 지우기·명령은 꼭 여쭤봐요.") : dels.length ? t("믿고 맡기기여도 파일을 지울 때는 꼭 여쭤봐요.") : t("믿고 맡기기여도 명령을 실행할 때는 꼭 여쭤봐요.")}</p>{/if}
          {#if live.note}<p>{live.note}</p>{/if}
          {#if live.plan.length > 1}<p>{t("단계: {steps}. 단계마다 AI 가 따로 일해서 시간과 사용량이 더 들어요.", { steps: live.plan.map(stageName).join(" → ") })}</p>{/if}
        </div>
      </div>
    {/snippet}
  </DecideBox>
</section>

<style>
  .dock { margin: 0 var(--gutter, 28px) 10px; }
  .dock :global(.decide) { box-shadow: var(--shadow-raise); }
  .body { display: flex; flex-direction: column; gap: 8px; margin-top: -4px; }
  .sum { display: flex; align-items: center; gap: 6px; margin: 0; color: var(--text-2); font-size: var(--fs-small); }
  .plan { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 4px; max-height: 168px; overflow: auto; }
  .plan li { display: flex; align-items: flex-start; gap: 8px; font-size: var(--fs-small); color: var(--text-1); min-width: 0; }
  .plan li :global(svg) { flex: none; margin-top: 2px; color: var(--text-3); }
  .plan .n { flex: 1; min-width: 5em; overflow-wrap: anywhere; }
  .plan .k { flex: none; color: var(--text-3); font-size: var(--fs-tiny); white-space: nowrap; }
  .plan li.del .n, .plan li.del :global(svg), .plan li.del .k { color: var(--danger-text); }
  .plan li.more { padding-left: 22px; color: var(--text-3); }
  .plan .why { display: block; }
  .plan code { display: block; font: var(--fs-tiny)/1.5 "SF Mono", Menlo, Consolas, monospace; color: var(--text-2); overflow-wrap: anywhere; }
  .hint { color: var(--text-3); font-size: var(--fs-tiny); text-wrap: pretty; }
  .hint p { margin: 2px 0 0; }
  .hint:empty { display: none; }
  .other { border: 0; background: none; padding: 0; color: var(--text-2); font: inherit; font-size: var(--fs-small); text-decoration: underline; text-underline-offset: 3px; text-decoration-color: var(--border-strong); cursor: pointer; }
  .other:hover { color: var(--text-1); }
  .other:focus-visible { outline: 2px solid var(--focus); outline-offset: 2px; }
</style>
