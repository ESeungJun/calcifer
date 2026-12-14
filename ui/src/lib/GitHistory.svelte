<script lang="ts">
  // 오른쪽 패널 '저장 기록' 칸(이슈 111). git 을 모르는 사람도 읽게 쉬운 말로: 갈래·GitHub 과 같은지·저장 안 한 변경·최근 저장.
  import { api, errText, type GitChange, type GitSummary } from "../app";
  import Icon from "./Icon.svelte";
  import { ui } from "./store.svelte";
  import { ago } from "./time";

  let { id, summary }: { id: string; summary: GitSummary | null } = $props();

  let showChanged = $state(false);
  let open = $state<string | null>(null);
  let files = $state<Record<string, GitChange[] | "loading" | "error">>({});

  const KIND: Record<GitChange["kind"], string> = {
    added: "새 파일",
    untracked: "새 파일",
    modified: "바뀐 파일",
    deleted: "지운 파일",
    renamed: "이름 바뀜",
  };

  async function toggle(hash: string) {
    open = open === hash ? null : hash;
    if (!open || files[hash]) return;
    files[hash] = "loading";
    try {
      files[hash] = await api.gitCommitFiles(id, hash);
    } catch (e) {
      files[hash] = "error";
      ui.say(errText(e), true);
    }
  }
</script>

{#snippet changeList(list: GitChange[])}
  <ul class="files">
    {#each list as c (c.kind + c.path)}
      <li title={c.path}><span class="tag {c.kind}">{KIND[c.kind]}</span><span class="path">{c.path}</span></li>
    {/each}
  </ul>
{/snippet}

{#if !summary}
  <p class="empty">불러오는 중이에요.</p>
{:else if summary.state === "no_git"}
  <div class="empty">
    <b>git 이 없어요</b>
    <p>저장 기록을 보려면 이 컴퓨터에 git 이 있어야 해요. macOS 는 터미널에서 <code>xcode-select --install</code> 로 설치해요.</p>
  </div>
{:else if summary.state === "unsafe"}
  <div class="empty">
    <b>안전을 위해 저장 기록을 읽지 않았어요</b>
    <p>이 폴더의 git 설정에 프로그램을 실행하는 항목이 있어요. 남에게 받은 폴더라면 내용을 확인한 뒤 터미널에서 직접 살펴봐 주세요.</p>
  </div>
{:else if summary.state === "not_repo"}
  <div class="empty">
    <b>이 폴더는 저장 기록을 쓰지 않아요</b>
    <p>git 으로 관리하는 폴더면 여기에 언제 무엇을 저장했는지와 검토 요청이 보여요.</p>
  </div>
{:else}
  <div class="card">
    <div class="row">
      <span class="ic"><Icon name="branch" size={15} /></span>
      <div class="txt">
        <span class="lbl">작업 갈래</span>
        {#if summary.branch}<code class="name">{summary.branch}</code>{:else}<span class="name">특정 저장 기록을 꺼내 보는 중</span>{/if}
      </div>
    </div>
    <div class="row">
      {#if summary.state === "empty"}
        <span class="ic"><Icon name="about" size={15} /></span><span class="msg">아직 저장한 기록이 없어요.</span>
      {:else if !summary.upstream}
        <span class="ic"><Icon name="up" size={15} /></span><span class="msg">아직 GitHub 에 올리지 않은 갈래예요.</span>
      {:else if !summary.ahead && !summary.behind}
        <span class="ic ok"><Icon name="check" size={15} /></span><span class="msg">GitHub 과 같아요.</span>
      {:else}
        <div class="sync">
          {#if summary.ahead}<span><Icon name="up" size={13} />올리지 않은 저장 {summary.ahead}개</span>{/if}
          {#if summary.behind}<span><Icon name="down" size={13} />GitHub 에만 있는 저장 {summary.behind}개</span>{/if}
        </div>
      {/if}
    </div>
    <button class="row btnrow" type="button" disabled={!summary.changed.length} aria-expanded={showChanged}
      onclick={() => (showChanged = !showChanged)}>
      <span class="ic"><Icon name="edit" size={15} /></span>
      <span class="msg">{summary.changed.length ? `저장 안 한 변경 ${summary.changed.length}개` : "저장 안 한 변경이 없어요."}</span>
      {#if summary.changed.length}<svg class="chev" class:on={showChanged} viewBox="0 0 16 16" aria-hidden="true"><path d="M6 3.5 10.5 8 6 12.5" /></svg>{/if}
    </button>
    {#if showChanged}{@render changeList(summary.changed)}{/if}
  </div>

  {#if summary.commits.length}
    <div class="sec"><b>최근 저장</b><span>{summary.commits.length}개</span></div>
    <ol class="log">
      {#each summary.commits as c (c.hash)}
        {@const f = files[c.hash]}
        <li class:open={open === c.hash}>
          <button class="commit" type="button" aria-expanded={open === c.hash} onclick={() => toggle(c.hash)}>
            <span class="dot" class:local={summary.upstream && !c.pushed}></span>
            <span class="body">
              <span class="subj">{c.subject}</span>
              <span class="meta">
                <span class="who">{c.author}</span>
                <span class="when">{ago(c.at, ui.now)}</span>
              </span>
              {#if (summary.upstream && !c.pushed) || c.merge}
                <span class="tags">
                  {#if summary.upstream && !c.pushed}<span class="tag local">올리지 않음</span>{/if}
                  {#if c.merge}<span class="tag plain">갈래 합침</span>{/if}
                </span>
              {/if}
            </span>
          </button>
          {#if open === c.hash}
            <div class="detail">
              <p class="stat">파일 {c.files}개<span class="plus">+{c.insertions}</span><span class="minus">−{c.deletions}</span></p>
              {#if f === "loading"}<p class="muted">바뀐 파일을 읽는 중이에요.</p>
              {:else if f === "error"}<p class="muted">바뀐 파일을 읽지 못했어요.</p>
              {:else if f}{@render changeList(f)}{/if}
              <div class="acts">
                <code class="hash" title={c.hash}>{c.short}</code>
                {#if summary.web}
                  <button class="link" type="button" onclick={() => api.openUrl(`${summary.web}/commit/${c.hash}`).catch((e) => ui.say(errText(e), true))}>
                    GitHub 에서 보기<Icon name="external" size={12} />
                  </button>
                {/if}
              </div>
            </div>
          {/if}
        </li>
      {/each}
    </ol>
  {/if}
{/if}

<style>
  .empty { color: var(--text-3); margin: 8px 4px; word-break: keep-all; }
  .empty b { color: var(--text-1); display: block; margin-bottom: 4px; }
  .empty p { margin: 0; text-wrap: pretty; line-height: 1.55; }
  .card { border: 1px solid var(--border); border-radius: var(--r-lg); background: var(--surface); padding: 4px; display: flex; flex-direction: column; }
  .row { display: flex; align-items: center; gap: 10px; padding: 8px; min-width: 0; }
  .row + .row { border-top: 1px solid var(--border); }
  .btnrow { border: 0; border-top: 1px solid var(--border); background: none; text-align: left; color: inherit; font: inherit; cursor: pointer; border-radius: 0 0 var(--r-md) var(--r-md); }
  .btnrow:hover:not(:disabled) { background: var(--surface-hover); }
  .btnrow:disabled { cursor: default; }
  .ic { display: inline-grid; place-items: center; color: var(--text-3); flex: none; }
  .ic.ok { color: var(--success); }
  .txt { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .lbl { color: var(--text-3); font-size: var(--fs-tiny); }
  .name { color: var(--text-1); font-weight: 500; overflow-wrap: anywhere; }
  code.name { font-size: var(--fs-small); }
  .msg { flex: 1; color: var(--text-1); word-break: keep-all; }
  .sync { display: flex; flex-direction: column; gap: 4px; color: var(--text-1); }
  .sync span { display: inline-flex; align-items: center; gap: 6px; }
  .chev { width: 14px; height: 14px; fill: none; stroke: var(--text-3); stroke-width: 1.6; flex: none; transition: transform .12s ease; }
  .chev.on { transform: rotate(90deg); }
  .files { list-style: none; margin: 0; padding: 4px 8px 8px; display: flex; flex-direction: column; gap: 4px; }
  .files li { display: flex; align-items: center; gap: 6px; min-width: 0; }
  .path { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--text-2); }
  .tag { font-size: var(--fs-tiny); font-weight: 600; border-radius: var(--r-xs); padding: 1px 6px; flex: none; background: var(--surface-hover); color: var(--text-2); }
  .tag.added, .tag.untracked, .tag.local { background: var(--accent-soft); color: var(--accent-text); }
  .tag.deleted { background: color-mix(in srgb, var(--danger) 14%, transparent); color: var(--danger); }
  .sec { display: flex; justify-content: space-between; align-items: baseline; padding: 16px 4px 6px; }
  .sec b { color: var(--text-1); }
  .sec span { color: var(--text-3); font-size: var(--fs-tiny); }
  .log { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; position: relative; }
  .log::before { content: ""; position: absolute; left: 11px; top: 12px; bottom: 12px; width: 1px; background: var(--border); }
  .commit { width: 100%; display: flex; gap: 10px; padding: 8px 6px; border: 0; background: none; text-align: left; color: inherit; font: inherit; cursor: pointer; border-radius: var(--r-md); position: relative; }
  .commit:hover, li.open .commit { background: var(--surface-hover); }
  .dot { width: 11px; height: 11px; border-radius: 50%; border: 2px solid var(--text-3); background: var(--bg); flex: none; margin-top: 3px; }
  .dot.local { border-color: var(--accent); background: var(--accent-soft); }
  .body { display: flex; flex-direction: column; gap: 3px; min-width: 0; flex: 1; }
  .subj { color: var(--text-1); line-height: 1.4; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; overflow-wrap: anywhere; }
  .meta { display: flex; justify-content: space-between; gap: 8px; color: var(--text-3); font-size: var(--fs-tiny); }
  .who { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .when { flex: none; }
  .tags { display: flex; gap: 4px; flex-wrap: wrap; }
  .tag.plain { background: var(--surface-hover); }
  .detail { margin: 2px 0 8px 27px; display: flex; flex-direction: column; gap: 4px; }
  .detail .files { padding: 2px 0; }
  .stat { margin: 0; color: var(--text-2); display: flex; gap: 8px; }
  .plus { color: var(--success); }
  .minus { color: var(--danger); }
  .muted { margin: 0; color: var(--text-3); }
  .acts { display: flex; align-items: center; justify-content: space-between; gap: 8px; padding-top: 2px; }
  .hash { color: var(--text-3); font-size: var(--fs-tiny); }
  .link { display: inline-flex; align-items: center; gap: 4px; border: 0; background: none; color: var(--accent-text); cursor: pointer; font-size: var(--fs-tiny); padding: 2px 0; }
  .link:hover { text-decoration: underline; }
  @media (prefers-reduced-motion: reduce) { .chev { transition: none; } }
</style>
