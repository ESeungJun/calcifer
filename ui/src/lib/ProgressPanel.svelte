<script lang="ts">
  // 진행 상황 칸(이슈 112): 폴더마다 할 일(할 일·하는 중·끝남), 마지막 답의 '다음에 할 만한 것' 제안,
  // 쉬운 말 요약 한 줄, GitHub 열린 이슈(누를 때만 읽음). 제안은 눌러야 목록에 들어간다.
  import { untrack } from "svelte";
  import { api, errText, type Issues, type ProgressItem, type ProgressState, type ProgressView } from "../app";
  import { ui } from "./store.svelte";
  import { t, tk } from "../i18n/index.svelte";

  let { id, tick, changed, openPrs }: { id: string; tick: number; changed: number; openPrs: number } = $props();

  let data = $state<ProgressView | null>(null);
  let error = $state<string | null>(null);
  let text = $state("");
  let issues = $state<Issues | null>(null);
  let issuesBusy = $state(false);

  /** 'AI 에게 다음 할 일 묻기'가 입력창에 넣는 글. 답의 '## 다음에 할 일' 목록이 제안으로 뜬다 */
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
    { state: "doing", name: tk("하는 중") },
    { state: "todo", name: tk("할 일") },
    { state: "done", name: tk("끝남") },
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
    <li>{items.length ? t("할 일 {total}개 중 {done}개 끝남", { total: items.length, done }) : t("할 일이 아직 없어요")}</li>
    {#if changed}<li>{t("기록에 아직 안 남긴 변경 {n}개", { n: changed })}</li>{/if}
    {#if openPrs}<li>{t("열린 검토 요청 {n}개", { n: openPrs })}</li>{/if}
  </ul>

  {#if error}<p class="err" role="alert">{error}</p>{/if}

  <section aria-label={t("다음에 할 만한 것")}>
    <h4>{t("다음에 할 만한 것")}</h4>
    {#if data?.suggestions.length}
      <p class="hint">{t("마지막 답에서 찾았어요. 넣을 것만 눌러 주세요.")}</p>
      <ul class="sug">
        {#each data.suggestions as s (s)}
          <li><span>{s}</span><button class="btn" type="button" aria-label={t("'{s}' 할 일에 넣기", { s })} onclick={() => act(api.progressAdd(id, s))}>{t("넣기")}</button></li>
        {/each}
      </ul>
    {:else}
      <p class="hint">{t("AI 에게 물어보면 답에 나온 목록이 여기 떠요. 보내기 전에 입력창에서 고칠 수 있어요.")}</p>
    {/if}
    <button class="btn wide" type="button" onclick={ask}>{t("AI 에게 다음 할 일 묻기")}</button>
  </section>

  <form class="add" onsubmit={add}>
    <input bind:value={text} placeholder={t("할 일 더하기")} aria-label={t("새 할 일")} maxlength="300" />
    <button class="btn" type="submit" disabled={!text.trim()}>{t("더하기")}</button>
  </form>

  {#each GROUPS as g (g.state)}
    {@const list = items.filter((i) => i.state === g.state)}
    {#if list.length}
      <section aria-label={t(g.name)}>
        <h4>{t(g.name)} <small>{list.length}</small>
          {#if g.state === "done"}<button class="link" type="button" onclick={() => act(api.progressClearDone(id))}>{t("끝난 것 지우기")}</button>{/if}
        </h4>
        <ul class="items">
          {#each list as i (i.id)}
            <li class:done={i.state === "done"}>
              <span class="t">{i.text}</span>
              <!-- 긴 글은 줄 폭을 다 쓰고 단추는 아래 줄로 내려간다(이슈 303: 단추에 밀려 글이 좁게 꺾였음) -->
              <div class="acts">
              {#if i.state === "todo"}
                <button class="btn" type="button" aria-label={t("'{text}' 시작", { text: i.text })} title={t("이 일을 AI 에게 맡겨요")} disabled={sending} onclick={() => start(i)}>{t("시작")}</button>
                <!-- 표시(✓)만 있던 단추는 무엇을 하는지 알 수 없었다: 글자로 적는다(이슈 303) -->
                <button class="btn" type="button" aria-label={t("'{text}' 끝남으로 표시", { text: i.text })} title={t("직접 했으면 끝남으로 표시해요 (AI 에게 맡기지 않아요)")} onclick={() => mark(i, "done")}>{t("끝남으로 표시")}</button>
              {:else if i.state === "doing"}
                <button class="btn" class:go={begun?.item === i.id && begun.ran && !busy} type="button" aria-label={t("'{text}' 끝남으로 표시", { text: i.text })}
                  title={t("표시만 바꿔요. AI 가 하던 일은 멈추지 않아요.")} onclick={() => mark(i, "done")}>{t("끝남으로 표시")}</button>
              {:else}
                <button class="btn" type="button" aria-label={t("'{text}' 다시 하기", { text: i.text })} onclick={() => mark(i, "todo")}>{t("다시 하기")}</button>
              {/if}
              </div>
              <!-- 닫기·지우기 류 단추는 카드 오른쪽 위에 둔다(DESIGN_SYSTEM 원칙) -->
              <button class="x" type="button" aria-label={t("'{text}' 지우기", { text: i.text })} title={t("지우기")} onclick={() => remove(i)}>×</button>
              {#if i.state === "doing" && begun?.item === i.id}
                <p class="note" role="status">{begun.ran && !busy ? t("AI 가 답을 마쳤어요. 결과를 보고 다 됐으면 '끝남으로 표시'를 눌러 주세요.") : t("AI 에게 맡겼어요. 대화에서 진행을 볼 수 있어요.")}</p>
              {/if}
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
  .items li { flex-wrap: wrap; }
  .items .acts { display: flex; align-items: center; gap: 4px; margin-left: auto; }
  .items .note { flex-basis: 100%; margin: 0; color: var(--text-2); font-size: var(--fs-small); text-wrap: pretty; }
  .btn.go { background: var(--primary); color: var(--text-on-primary); border-color: var(--primary); }
  .sug li, .items li { display: flex; align-items: center; gap: 6px; padding: 6px 8px; border: 1px solid var(--border); border-radius: var(--r-md); }
  /* 지우기(×)는 카드 오른쪽 위. 그 자리만큼 오른쪽을 비워 글·단추와 겹치지 않게 한다 */
  .items li { position: relative; padding-right: 34px; }
  .items .x { position: absolute; top: 4px; right: 4px; }
  .sug span, .items .t { flex: 1; min-width: 5em; overflow-wrap: anywhere; color: var(--text-1); }
  /* 글이 한 줄에 들어가면 단추가 옆에, 길면 글이 줄 폭을 다 쓰고 단추는 아래 줄로 내려간다 */
  .items .t { flex: 1 1 auto; min-width: 0; text-wrap: pretty; }
  .items li.done .t { color: var(--text-3); text-decoration: line-through; }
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
