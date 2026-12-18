<script lang="ts">
  import More from "./More.svelte";
  // 오른쪽 패널 '검토 요청(PR)' 칸(이슈 111). 누르면 GitHub 페이지를 브라우저로 연다.
  // 이슈 154: 지금 갈래로 요청 만들기, 열린 요청의 검사 신호등·합치기, 검사가 실패하면 AI 에게 고쳐 달라고 하기
  import { api, errText, type Checks, type GitSummary, type Pr, type Prs } from "../app";
  import { copyText } from "./clipboard";
  import Icon from "./Icon.svelte";
  import { ui } from "./store.svelte";
  import { ago, isoSec } from "./time";
  import { t, tk } from "../i18n/index.svelte";

  let { id = "", prs, summary = null, onchange = () => {} }:
    { id?: string; prs: Prs | null; summary?: GitSummary | null; onchange?: () => void } = $props();
  const branch = $derived(summary?.branch ?? null);

  const STATE: Record<Pr["state"], string> = { OPEN: tk("열림"), MERGED: tk("합쳐짐"), CLOSED: tk("닫힘") };
  // 열린 것 먼저, 그 안에서는 최근 순
  const sorted = $derived(
    [...(prs?.items ?? [])].sort((a, b) => Number(b.state === "OPEN") - Number(a.state === "OPEN") || isoSec(b.updated_at) - isoSec(a.updated_at)),
  );

  let copied = $state(false);
  async function copy(text: string) {
    if (!(await copyText(text))) return;
    copied = true;
    setTimeout(() => (copied = false), 1500);
  }

  // gh 원문(영어)은 '자세히' 아래로 두고, 자주 나는 원인만 쉬운 말로
  function plain(detail: string | null): string {
    const d = (detail ?? "").toLowerCase();
    if (/could not resolve|network|connection|dial tcp/.test(d)) return t("GitHub 에 연결하지 못했어요. 인터넷 연결을 확인해 주세요.");
    if (/rate limit/.test(d)) return t("GitHub 에 너무 자주 물어봐서 잠시 막혔어요. 조금 뒤에 다시 불러와 주세요.");
    if (/not found|permission|403|404/.test(d)) return t("이 저장소의 검토 요청을 볼 권한이 없어요.");
    return t("잠시 뒤 다시 불러와 주세요.");
  }

  function go(url: string) {
    api.openUrl(url).catch((e) => ui.say(errText(e), true));
  }

  // 검사 신호등: 열린 요청만, 앞에서 5개까지 저절로 읽는다
  const LIGHT: Record<Checks["state"], string> = { pass: tk("검사 통과"), fail: tk("검사 실패"), pending: tk("검사 중"), none: tk("검사 없음") };
  let checks = $state<Record<number, Checks | "error">>({});
  /** 이미 물어본 요청(반응형이 아니라 다시 그려도 두 번 묻지 않는다). 목록을 새로 받으면 비운다 */
  let asked = new Set<number>();
  let seen: Prs | null = null;
  $effect(() => {
    // 목록을 새로 받으면(↻ 포함) 신호등도 새로 읽는다
    if (prs !== seen) {
      seen = prs;
      asked = new Set();
      checks = {};
    }
    const open = sorted.filter((p) => p.state === "OPEN").slice(0, 5);
    for (const p of open) {
      if (asked.has(p.number)) continue;
      asked.add(p.number);
      api.gitPrChecks(id, p.number).then((c) => (checks[p.number] = c), () => (checks[p.number] = "error"));
    }
  });

  let working = $state<string | null>(null);
  async function act(what: string, job: () => Promise<string>) {
    if (working) return;
    working = what;
    try {
      ui.say(await job());
      onchange();
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      working = null;
    }
  }

  // 확인 창이 떠 있는 동안에도 단추를 막는다(두 번 눌러 확인 약속이 남지 않게, 코드 리뷰)
  async function confirm(text: string, yes: string, no: string): Promise<boolean> {
    if (working) return false;
    working = "asking";
    try {
      return await ui.ask(text, yes, no);
    } finally {
      working = null;
    }
  }

  async function merge(p: Pr) {
    const c = checks[p.number];
    const warn = c === "error" || !c ? t("검사 결과를 읽지 못했어요.") : c.state === "fail" ? t("검사가 실패한 채로 합쳐요.") : c.state === "pending" ? t("검사가 아직 끝나지 않았어요.") : "";
    const v = { num: p.number, title: p.title, base: p.base, warn };
    const text = warn
      ? t("#{num} '{title}' 을 '{base}' 브랜치에 합칠까요?\n{warn}\n바꾼 기록이 한 기록으로 묶여 들어가요.", v)
      : t("#{num} '{title}' 을 '{base}' 브랜치에 합칠까요?\n바꾼 기록이 한 기록으로 묶여 들어가요.", v);
    const ok = await confirm(text, t("합치기"), t("취소"));
    if (ok) act("merge" + p.number, () => api.gitPrMerge(id, p.number, p.head_oid));
  }

  function askFix(p: Pr) {
    const c = checks[p.number];
    const failed = c && c !== "error" ? c.items.filter((i) => i.bucket === "fail" || i.bucket === "cancel").map((i) => i.name) : [];
    ui.fillComposer(
      id,
      failed.length
        ? t("검토 요청 #{num} 의 검사가 실패했어요({failed}). 실패 원인을 찾아 수정하고, 기록으로 남겨 줘.", { num: p.number, failed: failed.join(", ") })
        : t("검토 요청 #{num} 의 검사가 실패했어요. 실패 원인을 찾아 수정하고, 기록으로 남겨 줘.", { num: p.number }),
    );
  }

  // 지금 갈래로 검토 요청 만들기
  let making = $state(false);
  let title = $state("");
  let body = $state("");
  const mineOpen = $derived(sorted.some((p) => p.state === "OPEN" && p.head === branch));
  const canMake = $derived(prs?.state === "ok" && !!branch && !mineOpen && !["main", "master"].includes(branch ?? ""));
  function openForm() {
    title = summary?.commits[0]?.subject ?? "";
    body = "";
    making = true;
  }
  async function create(e: SubmitEvent) {
    e.preventDefault();
    if (!(await confirm(t("'{branch}' 브랜치로 검토 요청을 만들까요?\n저장소를 볼 수 있는 사람이 요청과 바뀐 내용을 볼 수 있어요.", { branch: branch ?? "" }), t("만들기"), t("취소")))) return;
    act("create", async () => {
      const url = await api.gitPrCreate(id, title, body);
      making = false;
      return t("검토 요청을 만들었어요. {url}", { url });
    });
  }
</script>

{#if !prs}
  <p class="empty">{t("불러오는 중이에요.")}</p>
{:else if prs.state === "no_gh"}
  <div class="empty">
    <b>{t("GitHub 연결 프로그램(gh)이 필요해요")}</b>
    <p>{t("검토 요청을 보려면 gh 를 설치하고 GitHub 에 로그인해 주세요.")}</p>
    <button class="link" type="button" onclick={() => go("https://cli.github.com/")}>{t("설치 안내 보기")}<Icon name="external" size={12} /></button>
  </div>
{:else if prs.state === "logged_out"}
  <div class="empty">
    <b>{t("GitHub 에 로그인해 주세요")}</b>
    <p>{t("터미널 앱을 열어 아래 명령을 붙여 넣고, 안내대로 로그인한 뒤 다시 불러와 주세요.")}</p>
    <div class="cmd"><code>gh auth login</code><button class="link" type="button" onclick={() => copy("gh auth login")}>{copied ? t("복사했어요") : t("복사")}</button></div>
  </div>
{:else if prs.state === "no_remote"}
  <div class="empty">
    <b>{t("GitHub 저장소와 이어져 있지 않아요")}</b>
    <p>{t("이 폴더를 GitHub 에 올리면 여기에서 검토 요청을 볼 수 있어요.")}</p>
  </div>
{:else if prs.state === "unsafe"}
  <div class="empty">
    <b>{t("안전을 위해 검토 요청을 읽지 않았어요")}</b>
    <p>{t("이 폴더에 프로그램을 실행하게 하는 설정이 들어 있어요. 남에게 받은 폴더라면 그분께 무엇을 넣었는지 확인해 주세요.")}</p>
  </div>
{:else if prs.state === "timeout"}
  <div class="empty">
    <b>{t("GitHub 이 제때 답하지 않았어요")}</b>
    <p>{t("인터넷 연결을 확인하고 위쪽 ↻ 버튼으로 다시 불러와 주세요.")}</p>
  </div>
{:else if prs.state === "error"}
  <div class="empty">
    <b>{t("검토 요청을 불러오지 못했어요")}</b>
    <p>{plain(prs.detail)}</p>
    {#if prs.detail}<details><summary>{t("자세히")}</summary><p class="raw">{prs.detail}</p></details>{/if}
  </div>
{:else}
  {#if canMake}
    {#if !summary?.upstream || summary.ahead}
      <p class="note">{t("'{branch}' 브랜치로 검토 요청을 만들려면 먼저 저장 기록 칸에서 GitHub 에 올려 주세요.", { branch: branch ?? "" })}</p>
    {:else if making}
      <form class="make" onsubmit={create}>
        <b>{t("'{branch}' 브랜치로 검토 요청 만들기", { branch: branch ?? "" })}</b>
        <!-- svelte-ignore a11y_autofocus -->
        <input bind:value={title} maxlength="120" placeholder={t("제목")} aria-label={t("검토 요청 제목")} autofocus disabled={!!working} />
        <textarea bind:value={body} maxlength="4000" rows="3" placeholder={t("무엇을 왜 바꿨는지 (비워도 돼요)")} aria-label={t("검토 요청 설명")} disabled={!!working}></textarea>
        <div class="macts">
          <button class="btn primary" type="submit" disabled={!!working || !title.trim()}>{working === "create" ? t("만드는 중") : t("만들기")}</button>
          <button class="btn" type="button" onclick={() => (making = false)}>{t("취소")}</button>
        </div>
      </form>
    {:else}
      <button class="btn newpr" type="button" onclick={openForm}><Icon name="plus" size={13} />{t("'{branch}' 브랜치로 검토 요청 만들기", { branch: branch ?? "" })}</button>
    {/if}
  {/if}
  {#if !sorted.length}
  <div class="empty">
    <b>{t("아직 검토 요청이 없어요")}</b>
    <p><More text={t("바꾼 내용을 합치기 전에 다른 사람에게 확인받는 요청이에요. 시도 브랜치를 GitHub 에 올린 뒤 위 버튼으로 만들 수 있어요.")} /></p>
  </div>
  {:else}
  <ul class="list">
    {#each sorted as p (p.number)}
      <li>
        <button class="pr" class:mine={branch !== null && p.head === branch} type="button" title={t("GitHub 에서 열기")} onclick={() => go(p.url)}>
          <span class="top">
            <span class="st {p.draft && p.state === 'OPEN' ? 'draft' : p.state.toLowerCase()}">{p.draft && p.state === "OPEN" ? t("초안") : t(STATE[p.state])}</span>
            <span class="num">#{p.number}</span>
            <span class="when">{ago(isoSec(p.updated_at), ui.now)}</span>
          </span>
          <span class="title">{p.title}</span>
          <span class="flow" title={t("{head} 브랜치를 {base} 에 합치려는 요청", { head: p.head, base: p.base })}><code>{p.head}</code><Icon name="up" size={11} /><code>{p.base}</code></span>
          {#if branch !== null && p.head === branch}<span class="here">{t("지금 브랜치의 요청")}</span>{/if}
        </button>
        {#if p.state === "OPEN"}
          {@const c = checks[p.number]}
          <div class="ops">
            {#if c && c !== "error"}
              <span class="light {c.state}" title={c.items.map((i) => `${i.name}: ${i.bucket}`).join("\n")}><span class="lamp"></span>{t(LIGHT[c.state])}</span>
            {:else if c === "error"}
              <span class="light none"><span class="lamp"></span>{t("검사 결과를 못 읽음")}</span>
            {:else}
              <span class="light none"><span class="lamp"></span>{t("검사 확인 중")}</span>
            {/if}
            {#if c && c !== "error" && c.state === "fail" && p.head === branch}
              <button class="link" type="button" onclick={() => askFix(p)}>{t("AI 에게 수정해 달라고 하기")}</button>
            {/if}
            {#if !p.draft}
              <button class="link merge" type="button" disabled={!!working} onclick={() => merge(p)}>{working === "merge" + p.number ? t("합치는 중") : t("합치기")}</button>
            {/if}
          </div>
        {/if}
      </li>
    {/each}
  </ul>
  {/if}
{/if}

<style>
  .empty { color: var(--text-3); margin: 8px 4px; word-break: keep-all; }
  .empty b { color: var(--text-1); display: block; margin-bottom: 4px; }
  .empty p { margin: 0 0 6px; text-wrap: pretty; line-height: 1.55; overflow-wrap: anywhere; }
  .list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 2px; }
  .pr {
    width: 100%; display: flex; flex-direction: column; gap: 4px; padding: 9px 8px; border: 0; background: none;
    text-align: left; color: inherit; font: inherit; cursor: pointer; border-radius: var(--r-md);
  }
  .pr:hover { background: var(--surface-hover); }
  .pr { border: 1px solid transparent; }
  .pr.mine { background: var(--surface); border-color: var(--border); }
  .top { display: flex; align-items: center; gap: 6px; }
  .st { font-size: var(--fs-tiny); font-weight: 600; border-radius: var(--r-xs); padding: 1px 6px; background: var(--surface-hover); color: var(--text-2); }
  .st.open { background: var(--accent-soft); color: var(--accent-text); }
  .st.merged { background: var(--success-soft); color: var(--success-text); }
  .num { color: var(--text-3); font-size: var(--fs-tiny); }
  .when { margin-left: auto; color: var(--text-3); font-size: var(--fs-tiny); flex: none; }
  .title { color: var(--text-1); line-height: 1.4; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; overflow-wrap: anywhere; }
  .flow { display: flex; align-items: center; gap: 4px; color: var(--text-3); font-size: var(--fs-tiny); min-width: 0; }
  .flow :global(svg) { transform: rotate(90deg); flex: none; }
  .flow code { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .here { color: var(--accent-text); font-size: var(--fs-tiny); }
  .cmd { display: flex; align-items: center; justify-content: space-between; gap: 8px; margin: 2px 0 6px; padding: 6px 8px; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--surface); }
  .cmd code { color: var(--text-1); }
  details summary { cursor: pointer; color: var(--text-3); font-size: var(--fs-tiny); }
  .raw { font-size: var(--fs-tiny); color: var(--text-3); margin-top: 4px; }
  /* 이슈 154: 만들기·신호등·합치기 */
  .note { margin: 4px 4px 10px; color: var(--text-3); font-size: var(--fs-small); word-break: keep-all; text-wrap: pretty; }
  .btn { border: 1px solid var(--border-strong); background: var(--surface); color: var(--text-1); border-radius: var(--r-md); padding: 5px 10px; cursor: pointer; font: inherit; font-size: var(--fs-small); display: inline-flex; align-items: center; gap: 4px; }
  .btn:hover:not(:disabled) { background: var(--surface-hover); }
  .btn.primary { background: var(--primary); border-color: var(--primary); color: var(--text-on-primary); }
  .btn.primary:hover:not(:disabled) { background: var(--primary-hover); }
  .btn:disabled, .link:disabled { opacity: .55; cursor: default; }
  .newpr { margin: 0 4px 10px; max-width: calc(100% - 8px); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .make { display: flex; flex-direction: column; gap: 6px; margin: 0 4px 10px; padding: 10px; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--surface); }
  .make b { font-size: var(--fs-small); overflow-wrap: anywhere; }
  .make input, .make textarea { border: 1px solid var(--border-strong); border-radius: var(--r-md); padding: 5px 8px; background: var(--bg); color: var(--text-1); font: inherit; font-size: var(--fs-small); resize: vertical; }
  .macts { display: flex; gap: 6px; }
  .ops { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; padding: 0 8px 8px; }
  .light { display: inline-flex; align-items: center; gap: 5px; font-size: var(--fs-tiny); color: var(--text-3); }
  .lamp { width: 8px; height: 8px; border-radius: 50%; background: var(--text-3); }
  .light.pass { color: var(--success-text); } .light.pass .lamp { background: var(--success-text); }
  .light.fail { color: var(--danger-text); } .light.fail .lamp { background: var(--danger-text); }
  .light.pending .lamp { background: var(--accent-text); }
  .merge { margin-left: auto; }
  .link { display: inline-flex; align-items: center; gap: 4px; border: 0; background: none; color: var(--accent-text); cursor: pointer; font-size: var(--fs-small); padding: 0; }
</style>
