<script lang="ts">
  // 변경 계획 확인(이슈 431 시안 2.1 B안): 입력창 바로 위 한 자리에서 정한다.
  // 허락 체크 상자·토글 없이, 무엇까지 할지를 번호 선택지 하나로 고른다(사용자: 토글이 애매한 UX).
  // 선택지 이름은 계획에 지울 파일·명령이 있는지에 따라 바뀐다.
  import { api, errText, type Live, type ServiceKind, type View } from "../app";
  import DecideBox, { type Option } from "./DecideBox.svelte";
  import Icon from "./Icon.svelte";
  import More from "./More.svelte";
  import { ui } from "./store.svelte";
  import { stageName } from "./turns";
  import { t } from "../i18n/index.svelte";

  let { id, plan, live, folderName, service = "claude", carried = false, onwrite }: {
    id: string; plan: View; live: Live; folderName: string; service?: ServiceKind;
    /** 바꾸던 일을 이어받은 계획(이슈 481): 그대로 두어도 앞에서 바꾼 파일은 남는다 */
    carried?: boolean;
    /** '계획 수정': 답을 보내지 않고 입력창으로. 거기 적어 보내면 계획을 고쳐 다시 보여 준다(이슈 483) */
    onwrite?: () => void;
  } = $props();

  /** 변경 전 사본이 없으면(live.note) 지우지 않는다(이슈 140) */
  const dels = $derived(live.note ? [] : (plan.deletes ?? []));
  /** 연결한 도구로 바깥에 하는 일(이슈 452) */
  const outs = $derived(plan.outs ?? []);
  /** Gemini CLI 는 명령을 돌리지 않는다(이슈 150). 연결한 도구와 명령은 한 번에 쓸 수 없어 도구가 있으면 명령을 건너뛴다(엔진과 같은 규칙) */
  const runs = $derived(service === "gemini" || outs.length ? [] : (plan.runs ?? []));
  const skipped = $derived(outs.length ? (plan.runs ?? []) : []);
  /** 시작을 고르면 연결한 도구까지 여는지. 카드에 보인 때만 연다: 할 일 목록이 있거나, 꼼꼼히라서 아래에 알린 때(이슈 452) */
  const tools = $derived(outs.length > 0 || !!live.tools);
  /** 보낸 선택지 자리. 고른 줄만 '시작 중'으로 바꾼다 */
  let answering = $state<number | null>(null);
  /** 지울 파일은 허락하기 전에 이름을 모두 볼 수 있어야 한다 */
  let allDels = $state(false);

  async function answer(at: number, yes: boolean, del: boolean, run: boolean, tools = false) {
    if (answering !== null) return; // 두 번 눌러 두 번 보내지 않게
    answering = at;
    try {
      await api.confirm(id, yes, yes && del, yes && run, yes && tools);
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      answering = null;
    }
  }

  type Pick = { opt: Option; go: (at: number) => unknown };
  const picks = $derived.by((): Pick[] => {
    const d = dels.length > 0;
    const r = runs.length > 0;
    const o = outs.length > 0;
    const keep: Pick = { opt: { label: t("그대로 두기"), desc: carried ? t("더 바꾸지 않아요. 이미 바꾼 파일은 그대로 남아요.") : o ? t("아무것도 하지 않아요.") : t("아무 파일도 바꾸지 않아요.") }, go: (at) => answer(at, false, false, false) };
    const edit: Pick = { opt: { label: t("계획 수정"), desc: t("아래에 바꿀 점을 적어 주세요.") }, go: () => onwrite?.() };
    if (!d && !r && !o) {
      return [{ opt: { label: t("변경 시작"), desc: live.note ? t("계획대로 파일을 바꿔요.") : t("계획대로 파일을 바꿔요. 끝난 뒤 되돌릴 수 있어요.") }, go: (at) => answer(at, true, false, false, tools) }, edit, keep];
    }
    const all = d && o ? t("지우기와 연결한 도구까지 하고 시작") : d && r ? t("계획대로 시작") : o ? t("연결한 도구까지 쓰고 시작") : d ? t("지우기까지 하고 시작") : t("명령까지 실행하고 시작");
    const files = t("{n}개", { n: dels.length });
    const allDesc = d && o
      ? t("파일 {files}를 지우고 연결한 도구로 할 일 {outs}도 해요. 도구로 한 일은 되돌릴 수 없어요.", { files, outs: t("{n}개", { n: outs.length }) })
      : d && r
        ? t("파일 {files} 지우기와 명령 {cmds} 실행까지 해요.", { files, cmds: t("{n}개", { n: runs.length }) })
        : o
          ? t("위에 적힌 {n}개도 해요. 도구로 한 일은 되돌릴 수 없어요.", { n: outs.length })
          : d
            ? t("파일 {n}개를 지워요. 되돌리기로 살릴 수 있어요.", { n: dels.length })
            : t("명령 {n}개를 실행해요.", { n: runs.length });
    const onlyDesc = d && o
      ? t("지우기와 연결한 도구로 할 일은 건너뛰어요.")
      : d && r
        ? t("지우기·명령은 건너뛰어요.")
        : o
          ? t("연결한 도구로 할 일은 건너뛰어요.")
          : d
            ? t("지우지 않고 남겨 둬요.")
            : t("명령은 건너뛰어요.");
    return [
      { opt: { label: all, desc: allDesc }, go: (at) => answer(at, true, d, r, tools) },
      { opt: { label: t("파일만 바꾸고 시작"), desc: onlyDesc }, go: (at) => answer(at, true, false, false) },
      edit,
      keep,
    ];
  });
  let box = $state<ReturnType<typeof DecideBox>>();
  /** 입력창에서 Esc: '계획 수정' 줄로 돌아온다. 그대로 두기 바로 앞이다 */
  export function focus() {
    box?.focus(picks.length - 2);
  }
  /** 그대로 두기는 늘 마지막 */
  const keepAt = $derived(picks.length - 1);
  const opts = $derived(picks.map((p, k) => (k === answering && k !== keepAt ? { ...p.opt, label: t("시작 중") } : p.opt)));
  const hinted = $derived(tools || !!plan.runs?.length || !!plan.runs_dropped || !!live.note || (ui.prefs.confirm === "trust" && dels.length > 0));
  /** 메시지만 보내는 계획일 수도 있어, 연결한 도구로 할 일이 있으면 파일을 바꾼다고 단정하지 않는다(이슈 452) */
  const where = $derived(outs.length ? t("파일은 '{folder}' 안에서만 바꿔요.", { folder: folderName }) : t("'{folder}' 안의 파일을 바꿔요.", { folder: folderName }));
  /** 단계 풀이는 첫 줄의 '자세히'에 둔다(이슈 442) */
  const steps = $derived(t("단계: {steps}. 단계마다 AI 가 따로 일해서 시간과 사용량이 더 들어요.", { steps: live.plan.map(stageName).join(" → ") }));
</script>

<section class="dock" aria-label={t("변경 계획 확인")}>
  <DecideBox bind:this={box} title={outs.length ? t("이대로 진행할까요?") : t("이대로 바꿀까요?")} cancel={keepAt} start={dels.length || runs.length || outs.length ? 1 : 0} disabled={answering !== null}
    options={opts} onpick={(k) => picks[k]?.go(k)}>
    {#snippet body()}
      <!-- 넘치면 스크롤되는 칸이라 키보드로도 내려 볼 수 있게 포커스를 받는다 -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div class="body" role="group" aria-label={t("계획 내용")} tabindex="0">
        <p class="sum" class:steps={live.plan.length > 1}><Icon name="folder" size={15} /><span>{#if live.plan.length > 1}<More text={`${where} ${steps}`} />{:else}{where}{/if}</span></p>
        <!-- 만든 AI 가 아닌 회사로 대화와 파일이 간다: 접지 않고 고르기 전에 알린다(이슈 482) -->
        {#if live.wary}<p class="sum steps"><Icon name="guide" size={15} /><span>{t("앞 안전 점검에서 {ai} 가 말한 것이 있어, '믿고 맡기기'여도 이번 계획은 먼저 보여 드려요.", { ai: live.wary })}</span></p>{/if}
        {#if live.checker}<p class="sum steps"><Icon name="external" size={15} /><span>{t("끝나면 {ai} 가 안전 점검을 해요. 이 대화와 첨부, 폴더의 파일을 {company} 로 보내요.", { ai: live.checker, company: ui.services.find((s) => s.id === live.checker)?.company ?? live.checker })}</span></p>{/if}
        {#if dels.length || runs.length || outs.length}
          <ul class="plan">
            <!-- 바깥에 하는 일은 되돌릴 수 없어 맨 앞에, 줄이지 않고 모두 보인다(이슈 452) -->
            {#each outs as o, k (k)}
              <li class="out"><Icon name="links" size={14} /><span class="n">{o}</span><span class="k">{t("연결한 도구")}</span></li>
            {/each}
            <!-- 되돌리지 못할 수 있는 명령을 먼저: 낮은 창에서 스크롤에 가려지지 않게(이슈 431 보안 리뷰) -->
            {#each runs as r (r.cmd)}
              <li class="run"><Icon name="terminal" size={14} /><span class="n"><span class="why">{r.why || t("무엇을 하는지 설명이 없어요. 모르면 '파일만 바꾸고 시작'을 골라 주세요.")}</span><code>{r.cmd}</code></span></li>
            {/each}
            {#each allDels ? dels : dels.slice(0, 5) as d (d)}
              <li class="del"><Icon name="trash" size={14} /><span class="n">{d}</span><span class="k">{t("지울 파일")}</span></li>
            {/each}
            {#if dels.length > 5 && !allDels}<li class="more"><button class="link sub" type="button" onclick={() => (allDels = true)}>{t("지울 파일 {n}개 더 보기", { n: dels.length - 5 })}</button></li>{/if}
          </ul>
        {/if}
        {#if hinted}<div class="hint">
          {#if plan.outs_left}<p>{t("목록이 길어서 나머지 {n}개는 하지 않아요.", { n: plan.outs_left })}</p>{/if}
          {#if skipped.length}<p>{t("명령은 연결한 도구와 함께 쓸 수 없어 이번에는 실행하지 않아요: {list}", { list: skipped.map((r) => r.why || r.cmd).join(", ") })}</p>{/if}
          {#if plan.runs_dropped}<p>{t("계획에 있던 명령 {n}개는 안전을 위해 실행하지 않아요(지우기·전역 설치·서버 띄우기·이어 붙인 명령 등).", { n: plan.runs_dropped })}</p>{/if}
          {#if plan.deletes?.length && live.note}<p>{t("변경 전 사본이 없어서 이번에는 파일을 지우지 않아요. 필요하면 끝난 뒤 직접 지워 주세요.")}</p>{/if}
          {#if live.tools && !outs.length && !runs.length}<p>{t("이 변경에서는 연결한 도구도 쓸 수 있어요.")}</p>{/if}
          {#if runs.length}
            {#if service === "codex"}
              <More text={t("Codex 는 명령을 하나하나 막지 못해요(실행해도 된다고 AI 에게 전하기만 하고, 인터넷이 막혀 설치는 Claude Code 에서만 돼요). 이 폴더 밖 파일도 바꾸지 못해요.")} />
            {:else}
              <More text={t("명령까지 실행하면 AI 가 만든 것을 직접 돌려 보며 확인해요(이 폴더 밖 파일은 못 바꾸고, 인터넷은 쓸 수 있어요). 목록에 없는 명령은 막고, 명령을 돌리는 동안에는 연결한 도구를 쓰지 않아요.")} />
            {/if}
          {/if}
          {#if plan.runs?.length && service === "gemini" && !outs.length}<p>{t("Gemini CLI 에서는 명령을 실행하지 않아요. 파일만 바꿔요. 명령까지 돌리려면 Claude Code 나 Codex 를 골라 주세요.")}</p>{/if}
          {#if ui.prefs.confirm === "trust" && (dels.length || runs.length || outs.length)}<p>{outs.length ? t("믿고 맡기기여도 되돌릴 수 없는 일은 먼저 여쭤봐요.") : dels.length && runs.length ? t("믿고 맡기기여도 지우기·명령은 꼭 여쭤봐요.") : dels.length ? t("믿고 맡기기여도 파일을 지울 때는 꼭 여쭤봐요.") : t("믿고 맡기기여도 명령을 실행할 때는 꼭 여쭤봐요.")}</p>{/if}
          {#if live.note}<p>{live.note}</p>{/if}
        </div>{/if}
      </div>
    {/snippet}
  </DecideBox>
</section>

<style>
  .dock { margin: 0 var(--gutter, 28px) 10px; }
  .dock :global(.decide) { box-shadow: var(--shadow-raise); }
  .body { display: flex; flex-direction: column; gap: 8px; max-height: 34vh; overflow: auto;
    /* 넘치면 아래(위) 끝에 옅은 선이 보인다: 다 내리면 글과 함께 움직이는 바탕이 선을 가린다.
       아래 선은 1px 올려 둔다: 칸 높이에 소수점이 있으면 넘치지 않아도 바탕 밑으로 선이 새어 보인다 */
    background: linear-gradient(var(--surface), var(--surface)) top / 100% 6px no-repeat local, linear-gradient(var(--surface), var(--surface)) bottom / 100% 6px no-repeat local,
      linear-gradient(var(--border-strong), var(--border-strong)) top / 100% 1px no-repeat scroll, linear-gradient(var(--border-strong), var(--border-strong)) left 0 bottom 1px / 100% 1px no-repeat scroll;
  }
  .body:focus-visible { outline: 2px solid var(--focus); outline-offset: 2px; }
  .sum { display: flex; align-items: flex-start; gap: 8px; margin: 0; color: var(--text-1); font-size: var(--fs-small); }
  .sum :global(svg) { flex: none; margin-top: 3px; color: var(--text-3); }
  .plan { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 4px; }
  .plan li { display: flex; align-items: flex-start; gap: 8px; font-size: var(--fs-small); color: var(--text-1); min-width: 0; }
  .plan li :global(svg) { flex: none; margin-top: 3px; color: var(--text-3); }
  .plan .n { flex: 1; min-width: 5em; overflow-wrap: anywhere; }
  .plan .k { flex: none; align-self: center; color: var(--text-3); font-size: var(--fs-tiny); white-space: nowrap; }
  .plan li.del .n, .plan li.del :global(svg) { color: var(--danger-text); }
  .plan li.more { padding-left: 22px; color: var(--text-3); }
  .plan .why { display: block; }
  .plan code { display: block; font: var(--fs-small)/1.5 "SF Mono", Menlo, Consolas, monospace; color: var(--text-3); overflow-wrap: anywhere; }
  .hint { color: var(--text-2); font-size: var(--fs-small); text-wrap: pretty; }
  .hint p { margin: 2px 0 0; }
  /* 낮은 창: 위의 계획 글이 보이도록 결정 자리를 줄인다(디자인 리뷰) */
  @media (max-height: 680px) {
    /* 단계 안내(시간·사용량)는 고르기 전에 알아야 해서 낮은 창에도 남긴다 */
    .sum:not(.steps) { display: none; }
    .body { max-height: 28vh; }
    .hint { font-size: var(--fs-tiny); }
    .dock :global(.decide) { gap: 6px; padding: 10px 14px 8px; }
    .dock :global(.opt) { padding-block: 4px; }
  }
</style>
