<script lang="ts">
  import { tick } from "svelte";
  import More from "./More.svelte";
  // 오른쪽 패널 '검토 요청(PR)' 칸(이슈 111). 누르면 GitHub 페이지를 브라우저로 연다.
  // 이슈 154: 지금 갈래로 요청 만들기, 열린 요청의 검사 신호등·합치기, 검사가 실패하면 AI 에게 고쳐 달라고 하기
  import { api, errText, type Checks, type GitSummary, type Pr, type Prs } from "../app";
  import GhLogin from "./GhLogin.svelte";
  import GhSetup from "./GhSetup.svelte";
  import Icon from "./Icon.svelte";
  import { ui } from "./store.svelte";
  import { ago, isoSec } from "./time";
  import { t, tk } from "../i18n/index.svelte";

  let { id = "", prs, summary = null, onchange = () => {} }:
    { id?: string; prs: Prs | null; summary?: GitSummary | null; onchange?: () => void } = $props();
  const branch = $derived(summary?.branch ?? null);
  let ghBusy = $state(false);

  const STATE: Record<Pr["state"], string> = { OPEN: tk("열림"), MERGED: tk("합쳐짐"), CLOSED: tk("닫힘") };
  // 열린 것 먼저, 그 안에서는 최근 순
  const sorted = $derived(
    [...(prs?.items ?? [])].sort((a, b) => Number(b.state === "OPEN") - Number(a.state === "OPEN") || isoSec(b.updated_at) - isoSec(a.updated_at)),
  );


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
  const CHECK: Record<Checks["state"], string> = { pass: "ok", fail: "no", pending: "", none: "" };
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
    const from = { author: p.author || t("알 수 없는 사람"), head: p.head };
    const text = [
      t("#{num} '{title}' 을 '{base}' 브랜치에 합칠까요?", { num: p.number, title: p.title, base: p.base }),
      // 남이 보낸 요청을 내 것으로 알고 합치지 않게 누가 어디서 보냈는지 보인다(이슈 483)
      p.fork ? t("{author} 님이 다른 저장소(포크)의 '{head}' 브랜치에서 보냈어요.", from) : t("{author} 님이 '{head}' 브랜치에서 보냈어요.", from),
      warn,
      t("바꾼 기록이 한 기록으로 묶여 들어가요."),
    ].filter(Boolean).join("\n");
    const ok = await confirm(text, t("합치기"), t("취소"));
    if (ok) act("merge" + p.number, () => api.gitPrMerge(id, p.number, p.head_oid));
  }

  function askFix(p: Pr) {
    const c = checks[p.number];
    const failed = c && c !== "error" ? c.items.filter((i) => i.bucket === "fail" || i.bucket === "cancel").map((i) => i.name.replace(/\s+/g, " ")) : [];
    ui.fillComposer(
      id,
      failed.length
        ? t("검토 요청 #{num} 의 검사가 실패했어요({failed}). 실패 원인을 찾아 수정하고, 기록으로 남겨 줘.", { num: p.number, failed: failed.join(", ") })
        : t("검토 요청 #{num} 의 검사가 실패했어요. 실패 원인을 찾아 수정하고, 기록으로 남겨 줘.", { num: p.number }),
    );
  }

  // 지금 갈래로 검토 요청 만들기
  // 적던 글은 패널을 접어도 남는다(이슈 483)
  const draft = $derived(ui.draftOf(id));
  /** 지금 브랜치에서 보낸 요청인지. 남의 복사 저장소(포크)는 브랜치 이름이 같아도 아니다 */
  // 포크를 내려받아 일하는 사람의 요청은 보낸 저장소의 주인이 이 폴더의 GitHub 주인과 같다
  const owner = $derived(summary?.web?.match(/^https:\/\/[^/]+\/([^/]+)\//)?.[1].toLowerCase() ?? "");
  const mine = (p: Pr) => branch !== null && p.head === branch && (!p.fork || (!!owner && p.owner?.toLowerCase() === owner));
  const mineOpen = $derived(sorted.some((p) => p.state === "OPEN" && mine(p)));
  const canMake = $derived(prs?.state === "ok" && !!branch && !mineOpen && !["main", "master"].includes(branch ?? ""));
  let titleBox = $state<HTMLInputElement>();
  async function openForm() {
    draft.from = branch ?? "";
    draft.title = summary?.commits[0]?.subject ?? "";
    draft.body = "";
    draft.making = true;
    // 누른 때만 초점을 옮긴다. 적던 칸이 남은 대화를 열 때 초점을 가져가지 않게 autofocus 는 쓰지 않는다
    await tick();
    titleBox?.focus();
  }
  async function create(e: SubmitEvent) {
    e.preventDefault();
    if (!(await confirm(t("'{branch}' 브랜치로 검토 요청을 만들까요?\n저장소를 볼 수 있는 사람이 요청과 바뀐 내용을 볼 수 있어요.", { branch: branch ?? "" }), t("만들기"), t("취소")))) return;
    act("create", async () => {
      const url = await api.gitPrCreate(id, draft.title, draft.body);
      draft.making = false;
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
    <GhSetup ondone={onchange} />
  </div>
{:else if prs.state === "logged_out"}
  <div class="empty">
    <b>{t("GitHub 에 로그인해 주세요")}</b>
    {#if !ghBusy}<p>{t("'GitHub 로그인'을 누르면 브라우저에서 코드를 입력해 로그인해요. 끝나면 검토 요청을 불러와요.")}</p>{/if}
    <GhLogin ondone={onchange} bind:busy={ghBusy} />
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
      <button class="btn s newpr" type="button" onclick={() => (ui.panelWant = { id, view: "history" })}>{t("저장 기록 열기")}</button>
    {:else if draft.making && draft.from === branch}
      <form class="make" onsubmit={create}>
        <b>{t("'{branch}' 브랜치로 검토 요청 만들기", { branch: branch ?? "" })}</b>
        <input bind:this={titleBox} bind:value={draft.title} maxlength="120" placeholder={t("제목")} aria-label={t("검토 요청 제목")} disabled={!!working} />
        <textarea bind:value={draft.body} maxlength="4000" rows="3" placeholder={t("무엇을 왜 바꿨는지 (비워도 돼요)")} aria-label={t("검토 요청 설명")} disabled={!!working}></textarea>
        <div class="macts">
          <button class="btn primary s" type="submit" disabled={!!working || !draft.title.trim()}>{working === "create" ? t("만드는 중") : t("만들기")}</button>
          <button class="btn s" type="button" onclick={() => (draft.making = false)}>{t("취소")}</button>
        </div>
      </form>
    {:else}
      <button class="btn s newpr" type="button" onclick={openForm}><Icon name="plus" size={13} />{t("'{branch}' 브랜치로 검토 요청 만들기", { branch: branch ?? "" })}</button>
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
        <button class="pr" type="button" title={t("{head} 브랜치를 {base} 에 합치려는 요청. 누르면 GitHub 에서 열어요", { head: p.head, base: p.base })} onclick={() => go(p.url)}>
          <span class="top">
            <span class="tag" class:ok={p.state === "MERGED"}>{p.draft && p.state === "OPEN" ? t("초안") : t(STATE[p.state])}</span>
            <span class="num">#{p.number}</span>
          </span>
          <span class="title">{p.title}</span>
          <span class="when">{mine(p) ? t("{ago} (지금 브랜치)", { ago: ago(isoSec(p.updated_at), ui.now) }) : ago(isoSec(p.updated_at), ui.now)}</span>
        </button>
        {#if p.state === "OPEN"}
          {@const c = checks[p.number]}
          <div class="ops">
            {#if c && c !== "error"}
              <span class="tag {CHECK[c.state]}" title={c.items.map((i) => `${i.name}: ${i.bucket}`).join("\n")}>{t(LIGHT[c.state])}</span>
            {:else if c === "error"}
              <span class="tag">{t("검사 결과를 못 읽음")}</span>
            {:else}
              <span class="tag">{t("검사 확인 중")}</span>
            {/if}
            <!-- 좁으면 버튼 묶음이 통째로 아래 줄 오른쪽으로 내려간다 -->
            <span class="btns">
              {#if c && c !== "error" && c.state === "fail" && mine(p)}
                <button class="btn s" type="button" onclick={() => askFix(p)}>{t("AI 에게 맡기기")}</button>
              {/if}
              {#if !p.draft}
                <button class="btn s" class:ghost={c && c !== "error" && c.state === "fail" && mine(p)} type="button" disabled={!!working} onclick={() => merge(p)}>{working === "merge" + p.number ? t("합치는 중") : t("합치기")}</button>
              {/if}
            </span>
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
  .list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 8px; }
  .list li { border: 1px solid transparent; box-shadow: var(--shadow-card); border-radius: var(--r-lg); background: var(--surface); overflow: hidden; }
  .pr {
    width: 100%; display: flex; flex-direction: column; gap: 4px; padding: 10px 12px; border: 0; background: none;
    text-align: left; color: inherit; font: inherit; cursor: pointer;
  }
  .pr:hover { background: var(--surface-hover); }
  .pr:focus-visible { outline-offset: -2px; border-radius: var(--r-md); }
  .top { display: flex; align-items: center; gap: 6px; }
  .num { color: var(--text-3); font-size: var(--fs-tiny); }
  .when { color: var(--text-3); font-size: var(--fs-tiny); }
  .title { color: var(--text-1); font-weight: 600; line-height: 1.4; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; overflow-wrap: anywhere; }
  details summary { color: var(--text-3); font-size: var(--fs-tiny); }
  .raw { font-size: var(--fs-tiny); color: var(--text-3); margin-top: 4px; }
  /* 이슈 154: 만들기·신호등·합치기 */
  .note { margin: 4px 4px 10px; color: var(--text-3); font-size: var(--fs-small); word-break: keep-all; text-wrap: pretty; }
  .newpr { margin: 0 4px 10px; max-width: calc(100% - 8px); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .make { display: flex; flex-direction: column; gap: 6px; margin: 0 4px 10px; padding: 10px; border: 1px solid transparent; box-shadow: var(--shadow-card); border-radius: var(--r-lg); background: var(--surface); }
  .make b { font-size: var(--fs-small); overflow-wrap: anywhere; }
  .macts { display: flex; gap: 6px; }
  .btns { margin-left: auto; display: flex; gap: 6px; }
  .ops { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; padding: 8px 12px; border-top: 1px solid var(--border); }
</style>
