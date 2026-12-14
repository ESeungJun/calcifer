<script lang="ts">
  // 오른쪽 패널 '검토 요청(PR)' 칸(이슈 111). 누르면 GitHub 페이지를 브라우저로 연다. 읽기만 한다.
  import { api, errText, type Pr, type Prs } from "../app";
  import { copyText } from "./clipboard";
  import Icon from "./Icon.svelte";
  import { ui } from "./store.svelte";
  import { ago, isoSec } from "./time";

  let { prs, branch }: { prs: Prs | null; branch: string | null } = $props();

  const STATE: Record<Pr["state"], string> = { OPEN: "열림", MERGED: "합쳐짐", CLOSED: "닫힘" };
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
    if (/could not resolve|network|connection|dial tcp/.test(d)) return "GitHub 에 연결하지 못했어요. 인터넷 연결을 확인해 주세요.";
    if (/rate limit/.test(d)) return "GitHub 에 너무 자주 물어봐서 잠시 막혔어요. 조금 뒤에 다시 불러와 주세요.";
    if (/not found|permission|403|404/.test(d)) return "이 저장소의 검토 요청을 볼 권한이 없어요.";
    return "잠시 뒤 다시 불러와 주세요.";
  }

  function go(url: string) {
    api.openUrl(url).catch((e) => ui.say(errText(e), true));
  }
</script>

{#if !prs}
  <p class="empty">불러오는 중이에요.</p>
{:else if prs.state === "no_gh"}
  <div class="empty">
    <b>GitHub 연결 프로그램(gh)이 필요해요</b>
    <p>검토 요청을 보려면 gh 를 설치하고 GitHub 에 로그인해 주세요.</p>
    <button class="link" type="button" onclick={() => go("https://cli.github.com/")}>설치 안내 보기<Icon name="external" size={12} /></button>
  </div>
{:else if prs.state === "logged_out"}
  <div class="empty">
    <b>GitHub 에 로그인해 주세요</b>
    <p>터미널 앱을 열어 아래 명령을 붙여 넣고, 안내대로 로그인한 뒤 다시 불러와 주세요.</p>
    <div class="cmd"><code>gh auth login</code><button class="link" type="button" onclick={() => copy("gh auth login")}>{copied ? "복사했어요" : "복사"}</button></div>
  </div>
{:else if prs.state === "no_remote"}
  <div class="empty">
    <b>GitHub 저장소와 이어져 있지 않아요</b>
    <p>이 폴더를 GitHub 에 올리면 여기에서 검토 요청을 볼 수 있어요.</p>
  </div>
{:else if prs.state === "unsafe"}
  <div class="empty">
    <b>안전을 위해 검토 요청을 읽지 않았어요</b>
    <p>이 폴더에 프로그램을 실행하게 하는 설정이 들어 있어요. 남에게 받은 폴더라면 그분께 무엇을 넣었는지 확인해 주세요.</p>
  </div>
{:else if prs.state === "timeout"}
  <div class="empty">
    <b>GitHub 이 제때 답하지 않았어요</b>
    <p>인터넷 연결을 확인하고 위쪽 ↻ 단추로 다시 불러와 주세요.</p>
  </div>
{:else if prs.state === "error"}
  <div class="empty">
    <b>검토 요청을 불러오지 못했어요</b>
    <p>{plain(prs.detail)}</p>
    {#if prs.detail}<details><summary>자세히</summary><p class="raw">{prs.detail}</p></details>{/if}
  </div>
{:else if !sorted.length}
  <div class="empty">
    <b>아직 검토 요청이 없어요</b>
    <p>바꾼 내용을 합치기 전에 다른 사람에게 확인받는 요청이에요. GitHub 에서 만들면 여기에 보여요.</p>
  </div>
{:else}
  <ul class="list">
    {#each sorted as p (p.number)}
      <li>
        <button class="pr" class:mine={branch !== null && p.head === branch} type="button" title="GitHub 에서 열기" onclick={() => go(p.url)}>
          <span class="top">
            <span class="st {p.draft && p.state === 'OPEN' ? 'draft' : p.state.toLowerCase()}">{p.draft && p.state === "OPEN" ? "초안" : STATE[p.state]}</span>
            <span class="num">#{p.number}</span>
            <span class="when">{ago(isoSec(p.updated_at), ui.now)}</span>
          </span>
          <span class="title">{p.title}</span>
          <span class="flow" title="{p.head} 갈래를 {p.base} 에 합치려는 요청"><code>{p.head}</code><Icon name="up" size={11} /><code>{p.base}</code></span>
          {#if branch !== null && p.head === branch}<span class="here">지금 갈래의 요청</span>{/if}
        </button>
      </li>
    {/each}
  </ul>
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
  .link { display: inline-flex; align-items: center; gap: 4px; border: 0; background: none; color: var(--accent-text); cursor: pointer; font-size: var(--fs-small); padding: 0; }
</style>
