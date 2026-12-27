<script lang="ts">
  // 안전 점검 결과 카드(이슈 149·482). 고칠 것을 목록으로 보이고, 두 AI 의 의견이 갈린 것은 까닭을 나란히 보여 고르게 한다.
  // 마지막 차례면 고른 것을 새 요청으로 보내고, 지난 차례면 무엇을 골랐는지만 보인다.
  import { tick } from "svelte";
  import { svcKind } from "../app";
  import Markdown from "../Markdown.svelte";
  import { chosen, fixRequest, reviewTitle, sorted, whoChecked, type Pick, type Review } from "./check";
  import ServiceIcon from "./ServiceIcon.svelte";
  import { ui } from "./store.svelte";
  import { t } from "../i18n/index.svelte";

  let { id, v, last = false, live = false, next, revertable = false, onpick }: {
    id: string; v: Review; last?: boolean;
    /** 이 차례가 아직 도는 중인지: 의견을 묻는 동안에는 고르기를 보이지 않는다 */
    live?: boolean;
    /** 다음 요청 글(지난 차례에서 무엇을 골랐는지 읽는다) */
    next?: string;
    /** 이 변경 전으로 되돌릴 수 있는지 */
    revertable?: boolean;
    onpick?: (text: string) => unknown;
  } = $props();

  const uid = $props.id();
  const s = $derived(sorted(v));
  const count = $derived(v.fixes?.length ?? 0);
  const who = $derived(whoChecked(v, live));
  const past = $derived(last ? null : chosen(v, next));
  /** 다른 AI 가 점검했는지. 그 지적으로 보내는 요청은 '믿고 맡기기'여도 엔진이 계획을 먼저 보여 준다 */
  const other = $derived(!!v.by && (v.by.taken ? v.by.service !== v.by.maker : !!v.maker && v.by.service !== v.maker));

  // 고른 값은 앱을 켜 둔 동안 대화를 옮겨도 남는다
  const keyOf = (fix: string) => `${id}|${v.index}|${v.version ?? 1}|${fix}`;
  const pickOf = (fix: string): Pick | undefined => ui.checkPicks[keyOf(fix)];
  const send = $derived([...s.same, ...s.only, ...s.split.filter((d) => pickOf(d.fix) === "fix").map((d) => d.fix)]);
  const keeps = $derived(s.split.filter((d) => pickOf(d.fix) !== "fix").map((d) => d.fix));
  const undecided = $derived(s.split.filter((d) => !pickOf(d.fix)).length);
  const open = $derived(last && !live);

  /** 갈린 것을 모두 그대로 두기로 해서 보낼 것이 없는지 */
  const allKept = $derived(!send.length && !undecided);

  let foot = $state<HTMLElement>();
  function pick(fix: string, p: Pick) {
    const before = undecided;
    ui.checkPicks[keyOf(fix)] = p;
    // 방금 다 골랐으면 보내기 버튼이 보이게 한다(작은 창에서는 화면 아래에 있다)
    if (before && !undecided) void tick().then(() => foot?.scrollIntoView?.({ block: "nearest" }));
  }

  let report = $state(false);
  const doneText = (fix: string) =>
    past?.[fix] === "fix" ? t("수정하기로 했어요.")
    : past?.[fix] === "keep" || (!past && pickOf(fix) === "keep") ? t("그대로 두기로 했어요.")
    : t("이 카드에서 수정을 요청하지 않았어요.");
</script>

{#snippet items(head: string, fixes: string[])}
  {#if fixes.length}
    {#if head}<h5>{head}</h5>{/if}
    <ul class="fixes">{#each fixes as f}<li>{f}</li>{/each}</ul>
  {/if}
{/snippet}

<div class="card review" data-head={open && count ? "" : undefined}>
  <div class="role" class:has-fix={count}>{reviewTitle(v, live)}</div>
  {#if who}
    <p class="who">{who}{#if v.by?.instead?.why === "gone" && last}{" "}<button class="link in" type="button" onclick={() => ui.openSettings("general", "ai-services")}>{t("연결하기")}</button>{/if}</p>
  {/if}
  {#if v.by?.instead?.note}
    <details class="raw"><summary>{t("자세히")}</summary><p>{v.by.instead.note}</p></details>
  {/if}
  {#if count}
    {@render items(s.split.length || s.only.length ? t("둘 다 수정하자고 해요") : "", s.same)}
    {@render items(v.opinion ? t("{ai} 가 수정하자고 해요 ({maker} 는 답하지 않았어요)", { ai: v.by?.service ?? "", maker: v.opinion.service }) : "", s.only)}
    {#if past && (s.same.length || s.only.length)}<div class="done">{doneText(s.same[0] ?? s.only[0])}</div>{/if}
    {#if s.split.length}
      <h5>{t("의견이 달라요")}</h5>
      <div class="splits">
        {#each s.split as d, i (d.fix)}
          <fieldset class="split" disabled={!onpick} aria-describedby="{uid}-a{i} {uid}-b{i}">
            <legend class="sr">{d.fix}</legend>
            <div class="op" id="{uid}-a{i}"><ServiceIcon kind={svcKind(v.by?.service ?? "")} size={18} /><div><b>{v.by?.service}</b>{d.fix}</div></div>
            <div class="op" id="{uid}-b{i}"><ServiceIcon kind={svcKind(v.opinion?.service ?? "")} size={18} /><div><b>{v.opinion?.service}</b>{d.why}</div></div>
            {#if open}
              <div class="ask">
                <div class="seg">
                  {#each [["fix", t("수정##점검")], ["keep", t("그대로 두기")]] as [p, label] (p)}
                    <label class:on={pickOf(d.fix) === p}><input type="radio" name="{uid}-{i}" value={p} checked={pickOf(d.fix) === p}
                      onchange={() => pick(d.fix, p as Pick)} />{label}</label>
                  {/each}
                </div>
                {#if !pickOf(d.fix)}<span>{t("어떻게 할지 골라 주세요.")}</span>{/if}
              </div>
            {:else if !last}<div class="ask">{doneText(d.fix)}</div>{/if}
          </fieldset>
        {/each}
      </div>
    {/if}
    {#if v.fixes_left}<div class="hint">{t("그 밖에 {n}건은 보고서에 있어요.", { n: v.fixes_left })}</div>{/if}
    {#if open}
      <div bind:this={foot}>
      <div class="acts">
        <button class="btn" type="button" disabled={!onpick || !send.length} title={onpick ? undefined : t("지금 일이 끝나면 누를 수 있어요")}
          onclick={() => onpick?.(fixRequest(send, keeps))}>{!s.split.length && !v.fixes_left ? t("모두 수정") : send.length ? t("{n}건 수정하기", { n: send.length }) : t("수정하기")}</button>
      </div>
      <div class="hint">
        <span>{allKept ? t("모두 그대로 둘게요. 더 할 일은 없어요.")
          : !send.length ? t("'수정'을 고르면 보낼 수 있어요. 모두 그대로 두면 더 할 일이 없어요.")
          : undecided ? t("고르지 않은 {n}건은 그대로 둬요.", { n: undecided }) : ""}</span>
        {#if send.length}
          {ui.prefs.confirm === "trust" && !other ? t("새 요청으로 보내고 바로 수정해요.") : t("새 요청으로 보내고 계획을 먼저 보여 드려요.")}
          {#if revertable}{t("수정한 뒤에는 위 카드에 '이 변경 전으로 되돌리기'가 생겨요.")}{/if}
        {/if}
      </div>
      <!-- 고를 때마다 보낼 수가 바뀐다: 화면 읽기 프로그램에는 이 한 줄만 알린다 -->
      {#if s.split.length}<span class="sr" role="status">{allKept ? t("모두 그대로 둘게요. 더 할 일은 없어요.") : t("보낼 것 {n}건", { n: send.length })}</span>{/if}
      </div>
    {/if}
  {:else if v.fixes_none}
    <p class="who">{t("수정할 것을 찾지 못했어요.")}</p>
  {:else}
    <p class="who">{t("목록으로 정리된 수정할 것은 없어요. 자세한 내용은 '보고서 보기'에서 확인해 주세요.")}</p>
  {/if}
  {#if v.html}
    <button class="link" type="button" aria-expanded={report} onclick={() => (report = !report)}>{report ? t("보고서 접기") : t("보고서 보기")}</button>
    {#if report}<div class="report"><Markdown html={v.html} /></div>{/if}
  {/if}
</div>

<style>
  .card { border: 1px solid transparent; border-radius: var(--r-xs) var(--r-xl) var(--r-xl) var(--r-xl); padding: 12px 16px 14px; background: var(--ai-bubble); word-break: keep-all; }
  .role { display: flex; gap: 6px; align-items: center; margin-bottom: 2px; font-weight: 600; color: var(--text-1); }
  .role.has-fix::before { content: ""; flex: none; width: 7px; height: 7px; border-radius: 50%; background: var(--accent); }
  .who { margin: 2px 0 0; color: var(--text-2); }
  .raw { margin-top: 4px; font-size: var(--fs-small); color: var(--text-3); }
  .raw p { margin: 4px 0 0; overflow-wrap: anywhere; }
  h5 { margin: 12px 0 0; font: inherit; font-size: var(--fs-small); font-weight: 600; color: var(--text-2); }
  .fixes { margin: 6px 0 0; padding-left: 20px; }
  .fixes li { margin: 2px 0; }
  .splits { margin-top: 8px; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--surface); }
  .split { min-width: 0; margin: 0; padding: 12px; border: 0; }
  .split + .split { border-top: 1px solid var(--border); }
  .op { display: grid; grid-template-columns: 18px 1fr; gap: 8px; margin: 0 0 8px; overflow-wrap: anywhere; }
  .op :global(.ic) { margin-top: 2px; }
  .op b { display: block; font-weight: 600; }
  .ask { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 12px; color: var(--text-2); font-size: var(--fs-small); }
  .ask label { color: var(--text-1); }
  .done { margin-top: 8px; font-size: var(--fs-small); color: var(--text-2); }
  .acts { display: flex; gap: 8px; margin-top: 12px; }
  .hint { margin-top: 8px; font-size: var(--fs-small); color: var(--text-3); text-wrap: pretty; }
  .card > .link { margin-top: 8px; }
  .report { margin-top: 6px; border-left: 2px solid var(--border); padding: 6px 0 6px 10px; color: var(--text-1); }
</style>
