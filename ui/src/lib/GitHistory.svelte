<script lang="ts">
  // 오른쪽 패널 '저장 기록' 칸(이슈 111). git 을 모르는 사람도 읽게 쉬운 말로: 갈래, GitHub 과 같은지, 기록에 안 남긴 변경, 최근 기록.
  // 낱개는 '기록'(커밋)이라 부른다. '저장'이라 하면 파일이 디스크에 안 저장된 것처럼 읽힌다(2회차 리뷰).
  import { api, errText, type GitChange, type GitSummary } from "../app";
  import Icon from "./Icon.svelte";
  import { ui } from "./store.svelte";
  import { isMac } from "./os";
  import { ago } from "./time";
  import { t, tk } from "../i18n/index.svelte";

  // onchange: 기록을 쓴 뒤(이슈 153) 패널이 저장 기록·파일 목록을 다시 읽게 한다
  let { id, summary, error = null, onchange = () => {} }:
    { id: string; summary: GitSummary | null; error?: string | null; onchange?: () => void } = $props();

  let showChanged = $state(false);
  let message = $state("");
  let tryName = $state("");
  let naming = $state(false);
  /** 지금 도는 쓰기(같은 것을 두 번 누르지 않게) */
  let working = $state<string | null>(null);
  /** 앱이 하지 않고 AI 에게 맡길 일(갈라진 기록 맞추기 등, 이슈 154): 알림 글과 입력창에 넣을 문장 */
  let handoff = $state<{ text: string; ask: string } | null>(null);
  let open = $state<string | null>(null);
  let files = $state<Record<string, GitChange[] | "loading" | "error">>({});

  // 다른 대화로 바뀌면 펼친 것을 접는다
  let shownFor = "";
  $effect(() => {
    if (shownFor === id) return;
    shownFor = id;
    showChanged = false;
    open = null;
    message = "";
    tryName = "";
    naming = false;
    handoff = null;
  });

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

  // 앱이 하지 않는 일을 AI 에게 넘길 때 넣는 문장. 오류 글(원격이 보낸 글이 섞일 수 있음)에서 뽑지 않고, 정해 둔 실패에만 정해 둔 문장을 쓴다(자동 보안 검사)
  // 엔진이 AI 에게 넘길 실패라고 표시했는지(commands.rs GitErr.handoff). 오류 글은 고른 언어로 바뀌어 글자로 비교하지 않는다(이슈 246)
  function handoffFor(what: string, e: unknown): string | null {
    if (!(e && typeof e === "object" && (e as { handoff?: unknown }).handoff === true)) return null;
    if (what === "pull") return t("GitHub 기록을 받아서 합쳐 줘. 부딪히는 곳은 하나씩 보여 주고 맞춰 줘.");
    if (what.startsWith("merge") && summary?.branch)
      return t("'{from}' 브랜치를 '{to}' 브랜치에 합쳐 줘. 부딪히는 곳은 하나씩 보여 주고 맞춰 줘.", { from: what.slice(5), to: summary.branch });
    return null;
  }

  // 기록 쓰기(이슈 153): 끝나면 알림을 띄우고 패널을 다시 읽는다
  async function run(what: string, job: () => Promise<string>) {
    if (working) return;
    working = what;
    handoff = null;
    try {
      ui.say(await job());
      onchange();
    } catch (e) {
      const text = errText(e);
      const ask = handoffFor(what, e);
      if (ask) handoff = { text, ask };
      else ui.say(text, true);
    } finally {
      working = null;
    }
  }

  // 올리기·받기(이슈 154): 무엇이 오가는지 먼저 묻는다
  async function push() {
    if (!summary) return;
    const n = summary.ahead;
    // 어디로 올라가는지 보여 준다(주인/이름)
    const where = summary.web ? `GitHub(${summary.web.replace("https://github.com/", "")})` : "GitHub";
    const what = summary.upstream
      ? t("기록 {n}개를 {where} 에 올릴까요?\n저장소를 볼 수 있는 사람은 올린 기록과 파일을 모두 볼 수 있어요.", { n, where })
      : t("'{branch}' 브랜치를 {where} 에 처음 올릴까요?\n저장소를 볼 수 있는 사람은 올린 기록과 파일을 모두 볼 수 있어요.", { branch: summary.branch ?? "", where });
    if (await confirm(what, t("올리기"), t("취소"))) run("push", () => api.gitSync(id, "push"));
  }

  async function pull() {
    if (!summary) return;
    if (summary.changed.length) return ui.say(t("기록에 안 남긴 변경이 있어요. 먼저 기록을 남긴 뒤 받아 주세요."), true);
    if (await confirm(t("GitHub 의 기록 {n}개를 받을까요?\n폴더 파일이 GitHub 의 상태로 바뀌어요.", { n: summary.behind }), t("받기"), t("취소"))) run("pull", () => api.gitSync(id, "pull"));
  }

  async function startLog() {
    const ok = await confirm(
      t("이 폴더의 지금 파일을 첫 기록으로 남기고, 그 뒤로 언제 무엇을 바꿨는지 남겨요.\n비밀 파일(.env)과 설치 폴더(node_modules)는 빼요. 폴더 안에 숨김 폴더 .git 이 생겨요."),
      t("기록 시작"),
      t("취소"),
    );
    if (ok) run("start", () => api.gitStart(id));
  }

  function record(e: SubmitEvent) {
    e.preventDefault();
    run("record", async () => {
      const said = await api.gitRecord(id, message);
      message = "";
      showChanged = false;
      return said;
    });
  }

  async function goBack(hash: string, subject: string) {
    if (summary?.changed.length) return ui.say(t("기록에 안 남긴 변경이 있어요. 먼저 기록을 남긴 뒤 돌아가 주세요."), true);
    let list: GitChange[];
    try {
      list = await api.gitRestorePreview(id, hash);
    } catch (e) {
      return ui.say(errText(e), true);
    }
    if (!list.length) return ui.say(t("지금과 같은 상태라 돌아갈 것이 없어요."));
    const n = (k: string) => list.filter((c) => c.kind === k).length;
    const parts = [
      n("added") && t("다시 생기는 파일 {n}개", { n: n("added") }),
      n("modified") && t("그때 내용으로 바뀌는 파일 {n}개", { n: n("modified") }),
      n("deleted") && t("사라지는 파일 {n}개", { n: n("deleted") }),
    ].filter(Boolean);
    const ok = await confirm(
      t("'{subject}' 때 상태로 돌아갈까요?\n{parts}.\n지금까지의 기록은 지우지 않아서, 다시 지금 상태로 돌아올 수 있어요.", { subject, parts: parts.join(", ") }),
      t("돌아가기"),
      t("취소"),
    );
    if (ok) run("restore", () => api.gitRestore(id, hash));
  }

  function newTry(e: SubmitEvent) {
    e.preventDefault();
    run("new", async () => {
      const said = await api.gitBranch(id, "new", tryName);
      tryName = "";
      naming = false;
      return said;
    });
  }

  async function branchAct(kind: "switch" | "merge" | "drop", name: string, only: number) {
    if (kind === "drop") {
      const text = only
        ? t("'{name}' 브랜치를 지울까요?\n합치지 않은 기록 {n}개도 함께 사라져요.", { name, n: only })
        : t("'{name}' 브랜치를 지울까요?", { name });
      if (!(await confirm(text, t("지우기"), t("취소")))) return;
    }
    if (kind === "merge" && !(await confirm(t("'{name}' 의 기록 {n}개를 '{branch}' 브랜치에 합칠까요?", { name, n: only, branch: summary?.branch ?? "" }), t("합치기"), t("취소")))) return;
    run(kind + name, () => api.gitBranch(id, kind, name));
  }

  // git 이 없을 때 맥의 개발 도구 설치 창을 앱이 띄운다(이슈 404)
  let gitAsked = $state(false);
  // 설치 창을 띄울 수 있는 운영체제인지는 엔진이 안다(못 물으면 화면의 짐작)
  let gitCan = $state<boolean | null>(null);
  $effect(() => {
    if (summary?.state === "no_git" && gitCan === null)
      api.prereqStatus().then((v) => (gitCan = !!v?.git_installable)).catch(() => (gitCan = isMac));
  });
  async function installGit() {
    try {
      await api.gitInstallStart();
      gitAsked = true;
    } catch (e) {
      ui.say(errText(e), true);
    }
  }

  const KIND: Record<GitChange["kind"], string> = {
    added: tk("새 파일"),
    untracked: tk("새 파일"),
    modified: tk("바뀐 파일"),
    deleted: tk("지운 파일"),
    renamed: tk("이름 바뀜"),
  };

  async function toggle(hash: string) {
    open = open === hash ? null : hash;
    // 한 번 실패했으면 다시 펼칠 때 다시 읽는다
    if (!open || (files[hash] && files[hash] !== "error")) return;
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
      <li title={c.path}><span class="tag {c.kind}">{t(KIND[c.kind])}</span><span class="path">{c.path}</span></li>
    {/each}
  </ul>
{/snippet}

{#if error}
  <div class="empty">
    <b>{t("저장 기록을 불러오지 못했어요")}</b>
    <p>{error}</p>
    <p>{t("위쪽 ↻ 버튼으로 다시 불러와 주세요.")}</p>
  </div>
{:else if !summary}
  <p class="empty">{t("불러오는 중이에요.")}</p>
{:else if summary.state === "no_git"}
  <div class="empty">
    <b>{t("기록을 읽는 프로그램(git)이 없어요")}</b>
    {#if gitCan ?? isMac}
      {#if gitAsked}
        <p role="status">{t("설치 창을 띄웠어요. 창에서 '설치'를 누르고, 끝나면 '다시 확인'을 눌러 주세요. 창이 안 보이면 Dock 이나 다른 창 뒤를 봐 주세요.")}</p>
      {:else}
        <p>{t("'설치 창 띄우기'를 누르면 macOS 의 개발 도구 설치 창이 떠요(10분 넘게 걸릴 수 있어요).")}</p>
      {/if}
      <div class="acts">
        <button class="btn" type="button" onclick={installGit}>{t("설치 창 띄우기")}</button>
        {#if gitAsked}<button class="btn" type="button" onclick={onchange}>{t("다시 확인")}</button>{/if}
      </div>
    {:else}
      <p>{t("git 을 설치하면 여기에 기록이 보여요. 설치 파일은 아래 주소에 있어요.")}</p>
      <button class="link" type="button" onclick={() => api.openUrl("https://git-scm.com/downloads").catch((e) => ui.say(errText(e), true))}>{t("git 내려받기")}<Icon name="external" size={12} /></button>
    {/if}
  </div>
{:else if summary.state === "unsafe"}
  <div class="empty">
    <b>{t("안전을 위해 저장 기록을 읽지 않았어요")}</b>
    <p>{t("이 폴더에 프로그램을 실행하게 하는 설정이 들어 있어요. 남에게 받은 폴더라면 그분께 무엇을 넣었는지 확인해 주세요. 대화와 파일 보기는 그대로 쓸 수 있어요.")}</p>
  </div>
{:else if summary.state === "not_repo"}
  <div class="empty">
    <b>{t("이 폴더는 변경 기록을 남기지 않고 있어요")}</b>
    <p>{t("기록을 시작하면 언제 무엇을 바꿨는지 남고, 마음에 안 들 때 그때 상태로 돌아갈 수 있어요.")}</p>
    <button class="btn primary start" type="button" disabled={!!working} onclick={startLog}>{working === "start" ? t("시작 중") : t("기록 시작")}</button>
  </div>
{:else}
  <div class="card">
    <div class="row">
      <span class="ic"><Icon name="branch" size={15} /></span>
      <div class="txt">
        <span class="lbl">{t("브랜치")} <span class="gloss">{t("(지금 기록을 쌓는 줄기)")}</span></span>
        {#if summary.branch}<code class="name">{summary.branch}</code>{:else}<span class="name">{t("지난 기록 하나를 꺼내 보는 중")}</span>{/if}
      </div>
    </div>
    <div class="row">
      {#if summary.state === "empty"}
        <span class="ic"><Icon name="about" size={15} /></span><span class="msg">{t("아직 남긴 기록이 없어요.")}</span>
      {:else if !summary.upstream}
        <span class="ic"><Icon name="up" size={15} /></span><span class="msg">{t("아직 GitHub 에 올리지 않은 브랜치예요.")}</span>
      {:else if !summary.ahead && !summary.behind}
        <span class="ic ok"><Icon name="check" size={15} /></span><span class="msg">{t("GitHub 과 같아요.")}</span>
      {:else}
        <div class="sync">
          {#if summary.ahead}<span><Icon name="up" size={13} />{t("GitHub 에 올리지 않은 기록 {n}개", { n: summary.ahead })}</span>{/if}
          {#if summary.behind}<span><Icon name="down" size={13} />{t("GitHub 에만 있는 기록 {n}개", { n: summary.behind })}</span>{/if}
        </div>
      {/if}
    </div>
    {#if summary.state === "ok" && summary.branch}
      {#if summary.remote}
        <div class="row acts2">
          {#if !summary.upstream || summary.ahead}
            <button class="btn primary" type="button" disabled={!!working} onclick={push}>
              <Icon name="up" size={13} />{working === "push" ? t("올리는 중") : summary.upstream ? t("올리기 ({n}개)", { n: summary.ahead }) : t("GitHub 에 올리기")}
            </button>
          {/if}
          {#if summary.upstream && summary.behind}
            <button class="btn" type="button" disabled={!!working} onclick={pull}><Icon name="down" size={13} />{working === "pull" ? t("받는 중") : t("받기 ({n}개)", { n: summary.behind })}</button>
          {/if}
          <button class="link check" type="button" disabled={!!working} onclick={() => run("fetch", () => api.gitSync(id, "fetch"))}>{working === "fetch" ? t("확인 중") : t("GitHub 새 기록 확인")}</button>
        </div>
      {:else}
        <div class="row acts2">
          <span class="msg sub">{t("GitHub 과 이어지지 않은 폴더예요.")}</span>
          <button class="link" type="button" onclick={() => ui.fillComposer(id, t("이 폴더를 GitHub 에 새 비공개 저장소로 만들어 올려 줘. 비밀 값이 들어간 파일은 빼 줘."))}>{t("AI 에게 맡기기")}</button>
        </div>
      {/if}
    {/if}
    {#if handoff}
      <div class="handoff" role="alert">
        <p>{handoff.text}</p>
        <div class="hacts">
          <button class="btn primary" type="button" onclick={() => { ui.fillComposer(id, handoff!.ask); handoff = null; }}>{t("AI 에게 맡기기")}</button>
          <button class="btn" type="button" onclick={() => (handoff = null)}>{t("닫기")}</button>
        </div>
      </div>
    {/if}
    <button class="row btnrow" type="button" disabled={!summary.changed.length} aria-expanded={showChanged}
      onclick={() => (showChanged = !showChanged)}>
      <span class="ic"><Icon name="edit" size={15} /></span>
      <span class="msg">{summary.changed.length ? t("기록에 아직 안 남긴 변경 {n}개", { n: summary.changed.length }) : t("기록에 안 남긴 변경이 없어요.")}</span>
      {#if summary.changed.length}<svg class="chev" class:on={showChanged} viewBox="0 0 16 16" aria-hidden="true"><path d="M6 3.5 10.5 8 6 12.5" /></svg>{/if}
    </button>
    {#if showChanged}{@render changeList(summary.changed)}{/if}
    {#if summary.changed.length && summary.branch}
      <form class="row rec" onsubmit={record}>
        <input bind:value={message} maxlength="200" placeholder={t("바꾼 내용 (비워도 돼요)")} aria-label={t("기록 설명")} disabled={!!working} />
        <button class="btn primary" type="submit" disabled={!!working}>{working === "record" ? t("남기는 중") : t("기록 남기기")}</button>
      </form>
    {/if}
  </div>

  {#if summary.state === "ok"}
    {@const others = (summary.branches ?? []).filter((b) => !b.current)}
    <div class="sec"><b>{t("시도 브랜치")}</b>{#if others.length}<span>{t("{n}개", { n: others.length })}</span>{/if}</div>
    <p class="hint">{t("지금 것을 그대로 두고 따로 수정해 볼 때 써요. 마음에 들면 합치고, 아니면 지우면 돼요.")}</p>
    {#if others.length}
      <ul class="branches">
        {#each others as b (b.name)}
          <li>
            <span class="bname"><Icon name="branch" size={13} /><code title={b.name}>{b.name}</code></span>
            <span class="bmeta">{b.only ? t("지금 브랜치에 없는 기록 {n}개", { n: b.only }) : t("지금 브랜치에 다 들어 있어요")}</span>
            <span class="bacts">
              <button class="link" type="button" disabled={!!working} onclick={() => branchAct("switch", b.name, b.only)}>{t("옮기기")}</button>
              {#if b.only && summary.branch}<button class="link" type="button" disabled={!!working} onclick={() => branchAct("merge", b.name, b.only)}>{t("합치기")}</button>{/if}
              <button class="link danger" type="button" disabled={!!working} onclick={() => branchAct("drop", b.name, b.only)}>{t("지우기")}</button>
            </span>
          </li>
        {/each}
      </ul>
    {/if}
    {#if naming}
      <form class="newtry" onsubmit={newTry}>
        <!-- svelte-ignore a11y_autofocus -->
        <input bind:value={tryName} maxlength="40" placeholder={t("시도 이름 (예: 새 메뉴판)")} aria-label={t("시도 이름")} autofocus disabled={!!working}
          onkeydown={(e) => e.key === "Escape" && (naming = false)} />
        <button class="btn primary" type="submit" disabled={!!working || !tryName.trim()}>{t("시작")}</button>
        <button class="btn" type="button" onclick={() => (naming = false)}>{t("취소")}</button>
      </form>
    {:else if summary.branch}
      <button class="btn newbtn" type="button" disabled={!!working} onclick={() => (naming = true)}><Icon name="plus" size={13} />{t("새 시도")}</button>
    {/if}
  {/if}

  {#if summary.commits.length}
    <div class="sec"><b>{t("최근 기록")}</b><span>{t("{n}개", { n: summary.commits.length })}</span></div>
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
                  {#if summary.upstream && !c.pushed}<span class="tag local">{t("안 올림")}</span>{/if}
                  {#if c.merge}<span class="tag plain">{t("브랜치 합침")}</span>{/if}
                </span>
              {/if}
            </span>
          </button>
          {#if open === c.hash}
            <div class="detail">
              <p class="stat" aria-label={t("파일 {files}개, {ins}줄 추가, {del}줄 지움", { files: c.files, ins: c.insertions, del: c.deletions })}>{t("파일 {n}개", { n: c.files })}<span class="plus" title={t("{n}줄 추가", { n: c.insertions })}>+{c.insertions}</span><span class="minus" title={t("{n}줄 지움", { n: c.deletions })}>−{c.deletions}</span></p>
              {#if f === "loading"}<p class="muted">{t("바뀐 파일을 읽는 중이에요.")}</p>
              {:else if f === "error"}<p class="muted">{t("바뀐 파일을 읽지 못했어요.")}</p>
              {:else if f}{@render changeList(f)}{/if}
              <div class="acts">
                <code class="hash" title={c.hash}>{c.short}</code>
                {#if c !== summary.commits[0] && summary.branch}
                  <button class="link" type="button" disabled={!!working} onclick={() => goBack(c.hash, c.subject)}>{t("이때로 돌아가기")}</button>
                {/if}
                {#if summary.web && /^[0-9a-f]{40}([0-9a-f]{24})?$/.test(c.hash)}
                  <button class="link" type="button" onclick={() => api.openUrl(`${summary.web}/commit/${c.hash}`).catch((e) => ui.say(errText(e), true))}>
                    {t("GitHub 에서 보기")}<Icon name="external" size={12} />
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
  .gloss { color: var(--text-3); font-weight: 400; }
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
  .tag.deleted { background: var(--danger-soft); color: var(--danger-text); }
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
  .plus { color: var(--success-text); }
  .minus { color: var(--danger-text); }
  .empty p + p { margin-top: 4px; }
  .empty .acts { margin-top: 6px; display: flex; flex-wrap: wrap; gap: 6px; }
  .muted { margin: 0; color: var(--text-3); }
  .acts { display: flex; align-items: center; justify-content: space-between; gap: 8px; padding-top: 2px; }
  .hash { color: var(--text-3); font-size: var(--fs-tiny); }
  .link { display: inline-flex; align-items: center; gap: 4px; border: 0; background: none; color: var(--accent-text); cursor: pointer; font-size: var(--fs-tiny); padding: 2px 0; }
  .link:hover { text-decoration: underline; }
  /* 기록 쓰기(이슈 153) */
  .btn { border: 1px solid var(--border-strong); background: var(--surface); color: var(--text-1); border-radius: var(--r-md); padding: 5px 10px; cursor: pointer; font: inherit; font-size: var(--fs-small); flex: none; display: inline-flex; align-items: center; gap: 4px; }
  .btn:hover:not(:disabled) { background: var(--surface-hover); }
  .btn.primary { background: var(--primary); border-color: var(--primary); color: var(--text-on-primary); }
  .btn.primary:hover:not(:disabled) { background: var(--primary-hover); }
  .btn:disabled { opacity: .55; cursor: default; }
  .start { margin-top: 10px; }
  /* 올리기·받기(이슈 154) */
  .acts2 { flex-wrap: wrap; gap: 8px; align-items: center; border-top: 1px solid var(--border); }
  .acts2 .check { margin-left: auto; }
  .msg.sub { color: var(--text-3); font-size: var(--fs-small); flex: 1 1 140px; }
  .handoff { margin: 0; padding: 10px 12px; border-top: 1px solid var(--border); background: var(--accent-soft); }
  .handoff p { margin: 0 0 8px; color: var(--text-1); font-size: var(--fs-small); word-break: keep-all; text-wrap: pretty; }
  .hacts { display: flex; gap: 6px; flex-wrap: wrap; }
  .rec { border-top: 1px solid var(--border); flex-wrap: wrap; }
  .rec input, .newtry input { flex: 1 1 140px; min-width: 0; border: 1px solid var(--border-strong); border-radius: var(--r-md); padding: 5px 8px; background: var(--bg); color: var(--text-1); font: inherit; font-size: var(--fs-small); }
  .hint { margin: 0 4px 8px; color: var(--text-3); font-size: var(--fs-small); word-break: keep-all; text-wrap: pretty; }
  .branches { list-style: none; margin: 0 0 8px; padding: 0; display: flex; flex-direction: column; gap: 2px; }
  .branches li { display: flex; flex-direction: column; gap: 2px; padding: 6px; border-radius: var(--r-md); }
  .branches li:hover { background: var(--surface-hover); }
  .bname { display: flex; align-items: center; gap: 6px; color: var(--text-1); min-width: 0; }
  .bname code { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: var(--fs-small); }
  .bmeta { color: var(--text-3); font-size: var(--fs-tiny); padding-left: 19px; }
  .bacts { display: flex; gap: 12px; padding-left: 19px; }
  .link.danger { color: var(--danger-text); }
  .link:disabled { opacity: .55; cursor: default; text-decoration: none; }
  .newtry { display: flex; gap: 6px; flex-wrap: wrap; margin: 0 4px; }
  .newbtn { margin: 0 4px; align-self: flex-start; }
  @media (prefers-reduced-motion: reduce) { .chev { transition: none; } }
</style>
