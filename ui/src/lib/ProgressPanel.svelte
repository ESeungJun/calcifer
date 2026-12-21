<script lang="ts">
  // 진행 상황 칸(이슈 112): 폴더마다 할 일(할 일·진행 중·완료), 마지막 답의 '추천 할 일' 제안,
  // 쉬운 말 요약 한 줄, GitHub 열린 이슈(누를 때만 읽음). 제안은 눌러야 목록에 들어간다.
  import { untrack } from "svelte";
  import GhSetup from "./GhSetup.svelte";
  import Icon from "./Icon.svelte";
  import StatusIcon from "./StatusIcon.svelte";
  import { api, errText, type Issues, type ProgressItem, type ProgressState, type ProgressView } from "../app";
  import { ui } from "./store.svelte";
  import { t, tk } from "../i18n/index.svelte";

  let { id, tick, changed, openPrs }: { id: string; tick: number; changed: number; openPrs: number } = $props();

  let data = $state<ProgressView | null>(null);
  let error = $state<string | null>(null);
  let text = $state("");
  let issues = $state<Issues | null>(null);
  let issuesBusy = $state(false);

  /** '다음 할 일 추천받기'가 입력창에 넣는 글. 답의 '## 다음에 할 일' 목록이 제안으로 뜬다 */
  const ASK_NEXT =
    // i18n-ok: 엔진이 답에서 '## 다음에 할 일' 제목을 찾아 제안을 뽑는다(엔진 글 번역 때 함께 바꾼다)
    "지금까지 이 폴더에서 한 일을 바탕으로 다음에 할 만한 일을 3~5개 골라 주세요. '## 다음에 할 일' 제목 아래 한 줄짜리 목록으로 써 주세요. 파일은 바꾸지 마세요.";

  const msgTick = $derived(ui.msgTicks[id] ?? 0);
  $effect(() => {
    void msgTick;
    void tick;
    untrack(load);
  });

  async function load() {
    try {
      data = await api.progressGet(id);
      error = null;
    } catch (e) {
      error = errText(e);
    }
  }

  async function act(p: Promise<ProgressView>) {
    try {
      data = await p;
    } catch (e) {
      ui.say(errText(e), true);
    }
  }

  async function add(e: SubmitEvent) {
    e.preventDefault();
    if (!text.trim()) return;
    await act(api.progressAdd(id, text));
    text = "";
  }

  async function loadIssues() {
    issuesBusy = true;
    try {
      issues = await api.gitIssues(id);
    } catch (e) {
      issues = { state: "error", items: [], detail: errText(e) };
    } finally {
      issuesBusy = false;
    }
  }

  const items = $derived(data?.items ?? []);
  const done = $derived(items.filter((i) => i.state === "done").length);
  const GROUPS: { state: ProgressState; name: string }[] = [
    { state: "doing", name: tk("진행 중") },
    { state: "todo", name: tk("할 일") },
    { state: "done", name: tk("완료") },
  ];
  const ISSUE_STATE: Record<string, string> = {
    no_gh: tk("GitHub 도구(gh)가 없어 이슈를 읽지 못했어요."),
    logged_out: tk("GitHub 에 로그인하면 이슈가 보여요."),
    no_remote: tk("GitHub 과 이어진 폴더가 아니에요."),
    unsafe: tk("이 폴더 설정이 안전하지 않아 읽지 않았어요."),
    timeout: tk("GitHub 이 답하지 않아요. 잠시 뒤 다시 눌러 주세요."),
  };
  const ask = () => (ui.picked = { id, text: ASK_NEXT });
  // '시작'으로 AI 에게 맡긴 할 일과 그 대화가 지금 일하는 중인지(이슈 328)
  const begun = $derived(ui.started[id]);
  const busy = $derived(!!ui.row(id)?.live);

  /** 표시만 바꾼다(AI 에게 맡기지 않음) */
  async function mark(i: ProgressItem, to: ProgressState) {
    await act(api.progressMove(id, i.id, to));
    if (begun?.item === i.id) delete ui.started[id];
  }
  /** 시작: 그 일을 이 대화에 바로 보내고, 보냈으면 '하는 중'으로 옮긴다.
   *  못 보냈으면(설치·로그인 전 등) 그대로 '할 일'에 남아 다시 시작할 수 있다. 연달아 눌러도 한 번만 보낸다(이슈 338) */
  let sending = $state(false);
  async function start(i: ProgressItem) {
    if (sending) return;
    sending = true;
    try {
      if (await ui.startTodo(id, i.id, i.text)) await act(api.progressMove(id, i.id, "doing"));
    } finally {
      sending = false;
    }
  }
  async function remove(i: ProgressItem) {
    await act(api.progressRemove(id, i.id));
    if (begun?.item === i.id) delete ui.started[id];
  }
</script>

<div class="pg">
  <ul class="sum" aria-label={t("요약")}>
    <li>{items.length ? t("할 일 {total}개 중 {done}개 완료", { total: items.length, done }) : t("할 일이 아직 없어요")}</li>
    {#if changed}<li>{t("기록에 아직 안 남긴 변경 {n}개", { n: changed })}</li>{/if}
    {#if openPrs}<li>{t("열린 검토 요청 {n}개", { n: openPrs })}</li>{/if}
  </ul>

  {#if error}<p class="err" role="alert">{error}</p>{/if}

  <section aria-label={t("추천 할 일")}>
    <h4>{t("추천 할 일")}</h4>
    {#if data?.suggestions.length}
      <p class="hint">{t("마지막 답에서 찾은 추천이에요.")}</p>
      <ul class="sug">
        {#each data.suggestions as s (s)}
          <li><span>{s}</span><button class="btn" type="button" aria-label={t("'{s}' 할 일에 추가", { s })} onclick={() => act(api.progressAdd(id, s))}>{t("추가")}</button></li>
        {/each}
      </ul>
    {:else}
      <p class="hint">{t("AI 답에 나온 목록이 여기 떠요.")}</p>
    {/if}
    <button class="btn wide" type="button" onclick={ask}>{t("다음 할 일 추천받기")}</button>
  </section>

  <form class="add" onsubmit={add}>
    <input bind:value={text} placeholder={t("할 일 추가")} aria-label={t("새 할 일")} maxlength="300" />
    <button class="btn" type="submit" disabled={!text.trim()}>{t("추가")}</button>
  </form>

  {#each GROUPS as g (g.state)}
    {@const list = items.filter((i) => i.state === g.state)}
    {#if list.length}
      <section aria-label={t(g.name)}>
        <h4>{t(g.name)} <small>{list.length}</small>
          {#if g.state === "done"}<button class="link" type="button" onclick={() => act(api.progressClearDone(id))}>{t("완료 목록 정리")}</button>{/if}
        </h4>
        <ul class="items">
          {#each list as i (i.id)}
            <li class:done={i.state === "done"} class:doing={i.state === "doing"}>
              <!-- 지우기(×)는 카드 오른쪽 위 모서리에만 있다: 글은 그 옆을 돌아 흐르고 아래 줄부터는 카드 폭을 다 쓴다(이슈 303) -->
              <button class="x" type="button" aria-label={t("'{text}' 지우기", { text: i.text })} title={t("지우기")} onclick={() => remove(i)}><Icon name="close" size={13} /></button>
              <p class="t">{i.text}</p>
              <div class="acts">
              {#if i.state === "todo"}
                <button class="lk" type="button" aria-label={t("'{text}' 완료", { text: i.text })} title={t("직접 한 일을 완료로 옮겨요 (AI 에게 맡기지 않아요)")} onclick={() => mark(i, "done")}>{t("완료")}</button>
                <button class="btn pri only" type="button" aria-label={t("'{text}' 시작", { text: i.text })} title={t("AI 에게 맡기기")} disabled={sending} onclick={() => start(i)}><Icon name="play" size={13} /></button>
              {:else if i.state === "doing"}
                {#if begun?.item === i.id}
                  <p class="note" role="status">{#if !(begun.ran && !busy)}<StatusIcon status="running" />{/if}<span>{begun.ran && !busy ? t("답이 왔어요. 확인하고 완료를 눌러 주세요.") : t("AI 가 작업 중이에요.")}</span></p>
                {/if}
                <button class="btn" class:pri={begun?.item === i.id && begun.ran && !busy} type="button" aria-label={t("'{text}' 완료", { text: i.text })}
                  title={t("표시만 바꿔요. AI 작업은 멈추지 않아요.")} onclick={() => mark(i, "done")}><Icon name="check" size={12} />{t("완료")}</button>
              {:else}
                <span class="fin"><Icon name="check" size={12} />{t("완료")}</span>
                <button class="lk" type="button" aria-label={t("'{text}' 다시 하기", { text: i.text })} onclick={() => mark(i, "todo")}>{t("다시 하기")}</button>
              {/if}
              </div>
            </li>
          {/each}
        </ul>
      </section>
    {/if}
  {/each}

  <section aria-label={t("GitHub 이슈")}>
    <h4>{t("GitHub 열린 이슈")}</h4>
    {#if !issues}
      <button class="btn wide" type="button" disabled={issuesBusy} onclick={loadIssues}>{issuesBusy ? t("읽는 중…") : t("이슈 불러오기")}</button>
    {:else if issues.state === "ok"}
      {#if issues.items.length}
        <ul class="issues">
          {#each issues.items as it (it.number)}
            <li><button class="link" type="button" title={t("GitHub 에서 열기")} onclick={() => api.openUrl(it.url).catch((e) => ui.say(errText(e), true))}>#{it.number} {it.title}</button></li>
          {/each}
        </ul>
      {:else}
        <p class="hint">{t("열린 이슈가 없어요.")}</p>
      {/if}
    {:else}
      <p class="hint">{ISSUE_STATE[issues.state] ? t(ISSUE_STATE[issues.state]) : issues.detail ? t("이슈를 읽지 못했어요. ({detail})", { detail: issues.detail }) : t("이슈를 읽지 못했어요.")}</p>
      {#if issues.state === "no_gh"}<GhSetup ondone={loadIssues} />{/if}
      <button class="btn" type="button" onclick={loadIssues}>{t("다시 읽기")}</button>
    {/if}
  </section>
</div>

<style>
  .pg { display: flex; flex-direction: column; gap: 14px; word-break: keep-all; }
  .sum { list-style: none; margin: 0; padding: 10px 12px; border-radius: var(--r-md); background: var(--surface); border: 1px solid var(--border); display: flex; flex-direction: column; gap: 2px; color: var(--text-1); }
  .sum li + li { color: var(--text-2); }
  h4 { margin: 0 0 6px; font-size: var(--fs-small); color: var(--text-2); display: flex; align-items: center; gap: 6px; }
  h4 small { color: var(--text-3); font-weight: 400; }
  h4 .link { margin-left: auto; }
  .hint { margin: 0 0 6px; color: var(--text-3); font-size: var(--fs-small); text-wrap: pretty; }
  .err { margin: 0; color: var(--danger); }
  ul { list-style: none; margin: 0; padding: 0; }
  .sug, .items, .issues { display: flex; flex-direction: column; gap: 4px; margin-bottom: 6px; }
  .sug li, .items li { display: flex; align-items: center; gap: 6px; padding: 6px 8px; border: 1px solid var(--border); border-radius: var(--r-md); }
  .sug span, .items .t { flex: 1; min-width: 5em; overflow-wrap: anywhere; color: var(--text-1); }
  /* 할 일 카드: 위는 글(오른쪽 위 모서리에 ×), 아래는 상태 글과 단추 줄 */
  .items { gap: 6px; }
  .items li { display: block; padding: 10px 12px 8px; background: var(--surface); border-radius: var(--r-lg); }
  .items li:hover { border-color: var(--border-strong); }
  .items li.doing { border-color: var(--accent); }
  .items .x { float: right; display: grid; place-items: center; margin: -5px -7px 0 4px; }
  .items .t { display: block; margin: 0; min-width: 0; line-height: 1.5; text-wrap: pretty; }
  .items li.done .t { color: var(--text-3); text-decoration: line-through; }
  .items .acts { clear: both; display: flex; align-items: center; justify-content: flex-end; flex-wrap: wrap; gap: 4px 10px; margin-top: 8px; }
  /* 글이 두 줄로 꺾여도 도는 아이콘은 첫 줄 가운데에 둔다 */
  .items .note :global(.ico) { height: 18px; height: 1lh; }
  .items .note { flex: 1 1 12em; display: flex; align-items: flex-start; gap: 6px; margin: 0; color: var(--accent-text); font-size: var(--fs-small); text-wrap: pretty; }
  .items .fin { margin-right: auto; display: inline-flex; align-items: center; gap: 4px; color: var(--success-text); font-size: var(--fs-small); font-weight: 600; }
  .items .btn { display: inline-flex; align-items: center; gap: 5px; }
  .btn.pri { background: var(--primary); color: var(--text-on-primary); border-color: var(--primary); }
  .btn.only { padding: 5px 9px; }
  .btn.pri:hover { background: var(--primary-hover); }
  .lk { border: 0; background: none; padding: 4px 2px; font: inherit; font-size: var(--fs-small); color: var(--text-2); cursor: pointer; border-radius: var(--r-sm); }
  .lk:hover { color: var(--text-1); text-decoration: underline; }
  .add { display: flex; gap: 6px; }
  .add input { flex: 1; min-width: 0; font: inherit; color: var(--text-1); background: var(--bg); border: 1px solid var(--border); border-radius: var(--r-md); padding: 6px 8px; }
  .btn { flex: none; font: inherit; font-size: var(--fs-small); color: var(--text-1); background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-md); padding: 4px 9px; cursor: pointer; }
  .btn:hover { background: var(--surface-hover); }
  .btn:disabled { opacity: .5; cursor: default; }
  .btn.wide { width: 100%; padding: 6px 9px; }
  .x { flex: none; width: 24px; height: 24px; border: 0; background: none; color: var(--text-3); border-radius: var(--r-sm); cursor: pointer; font-size: var(--fs-body); }
  .x:hover { background: var(--surface-hover); color: var(--text-1); }
  .link { border: 0; background: none; padding: 0; color: var(--accent); cursor: pointer; font: inherit; font-size: var(--fs-small); text-align: left; overflow-wrap: anywhere; }
</style>
