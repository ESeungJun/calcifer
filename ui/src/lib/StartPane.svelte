<script lang="ts">
  // 새 대화 시작: 일할 폴더를 고르거나 새로 만든다(F1). 고르면 그 폴더의 대화가 열린다.
  import logo from "../assets/calcifer.svg";
  import { t } from "../i18n/index.svelte";
  import { api, errText, type Readiness } from "../app";
  import { ui } from "./store.svelte";
  import Switch from "./Switch.svelte";

  let naming = $state(false);
  let name = $state("");
  let busy = $state(false);
  // 기록을 남기지 않는 대화(이슈 136). 누르기 전에 무엇이 달라지는지 바로 아래에 보여 준다.
  // ＋ 메뉴의 '기록 남기지 않는 대화'로 열면 켜진 채로 시작한다(이슈 432, ui.startSecret)
  const secret = $derived(ui.startSecret);

  const trust = $derived(ui.prefs.confirm === "trust");
  const first = $derived(ui.loaded && !ui.rows.length);
  let readiness = $state<Readiness>("unknown");
  const needLogin = $derived(readiness === "missing" || readiness === "logged_out");
  $effect(() => {
    if (!first) return;
    api.readiness(ui.prefs.service ?? "Claude Code", ui.accountOf(ui.prefs.service ?? "Claude Code")).then((r) => (readiness = r ?? "unknown")).catch(() => (readiness = "unknown"));
  });
  const recent = $derived([...new Map(ui.rows.map((r) => [r.folder, r.folder_name])).entries()].slice(0, 5));

  async function choose() {
    busy = true;
    try {
      const f = await api.pickFolder();
      if (f) await ui.startIn(f, secret);
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      busy = false;
    }
  }

  async function make() {
    const n = name.trim();
    if (!n) return;
    busy = true;
    try {
      const f = await api.makeFolder(n);
      await ui.startIn(f, secret);
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      busy = false;
    }
  }
</script>

<section class="start">
  <img class="logo" src={logo} alt="" />
  <h1>{t("어느 폴더에서 일할까요?")}</h1>
  {#if first}
    <p>{t("폴더를 고르면 AI 가 그 폴더 안에서만 읽고 써요.")}</p>
    <!-- 첫 실행 안내(이슈 172): 대화가 하나도 없을 때만. 설치·로그인 전이면 그것을 첫 단계로(이슈 124: 입력창 위 단추로 끝냄) -->
    <ol class="steps" aria-label={t("처음 쓰는 방법")}>
      {#if needLogin}<li><b>{readiness === "missing" ? t("AI 프로그램 설치·로그인") : t("AI 서비스 로그인")}</b><span>{readiness === "missing" ? t("처음 한 번만 해요. 폴더를 고르면 입력창 위의 '설치하기'와 '로그인하기'로 끝낼 수 있어요.") : t("처음 한 번만 해요. 폴더를 고르면 입력창 위의 '로그인하기'로 끝낼 수 있어요.")}</span></li>{/if}
      <li><b>{t("폴더 고르기")}</b><span>{t("일할 폴더를 고르거나 새로 만들어요.")}</span></li>
      <li><b>{t("하고 싶은 일 쓰기")}</b><span>{t("질문도 되고, 파일을 만들거나 수정해 달라고 해도 돼요.")}</span></li>
      <li><b>{trust ? t("결과 확인하기") : t("바꿀 땐 계획 확인")}</b><span>{trust ? t("마음에 안 들면 '변경 되돌리기'로 돌려요.") : t("'변경 시작'을 눌러야 바꿔요.")}</span></li>
    </ol>
  {:else}
    <p>{t("폴더를 고르면 AI 가 그 폴더 안에서만 읽고 써요.")} {trust ? t("파일을 바꿔야 하면 바로 바꾸고, 끝난 뒤 되돌릴 수 있어요.") : t("파일을 바꾸기 전에는 계획을 먼저 보여 드려요.")}</p>
  {/if}
  <div class="acts">
    <button class="btn primary" type="button" disabled={busy} onclick={choose}>{t("폴더 고르기")}</button>
    <button class="btn" type="button" disabled={busy} onclick={() => (naming = !naming)}>{t("새 폴더 만들기")}</button>
  </div>
  <div class="secret">
    <Switch label={t("기록 남기지 않기")} checked={secret} onchange={(v) => (ui.startSecret = v)} />
    <div>
      <b>{t("기록 남기지 않기")}</b>
      <span>{secret ? t("이 대화는 저장하지 않고 기억에도 쓰지 않아요. 탭을 닫거나 앱을 끄면 사라져요.") : t("켜면 이 대화를 저장하지 않아요.")}</span>
    </div>
  </div>
  {#if naming}
    <form class="name" onsubmit={(e) => { e.preventDefault(); make(); }}>
      <!-- svelte-ignore a11y_autofocus -->
      <input bind:value={name} placeholder={t("폴더 이름 (예: 가게 홈페이지)")} maxlength="40" autofocus aria-label={t("새 폴더 이름")} />
      <button class="btn primary" type="submit" disabled={busy || !name.trim()}>{t("만들기")}</button>
      <span class="hint">{t("문서 폴더 안 Calcifer 폴더에 만들어요.")}</span>
    </form>
  {/if}
  {#if recent.length}
    <div class="recent">
      <div class="lbl">{t("최근 폴더")}</div>
      {#each recent as [folder, fname] (folder)}
        <button class="row" type="button" title={folder} onclick={() => ui.startIn(folder, secret)}>
          <b>{fname}</b><span>{folder}</span>
        </button>
      {/each}
    </div>
  {/if}
</section>

<style>
  .start { margin: auto; width: min(520px, 90%); text-align: center; display: flex; flex-direction: column; align-items: center; gap: 12px; padding: 40px 0; }
  .logo { width: 44px; height: 44px; }
  h1 { margin: 4px 0 0; font-size: var(--fs-title); text-wrap: balance; }
  p { margin: 0; color: var(--text-2); text-wrap: pretty; }
  .acts { display: flex; gap: 8px; margin-top: 8px; }
  .btn { font-weight: 500; font-size: var(--fs-body); color: var(--text-1); background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-md); padding: 9px 16px; cursor: pointer; }
  .btn:hover { background: var(--surface-hover); }
  .btn.primary { background: var(--primary); color: var(--text-on-primary); border-color: var(--primary); }
  .btn.primary:hover { background: var(--primary-hover); }
  .btn:disabled { opacity: .55; cursor: default; }
  .name { display: flex; flex-wrap: wrap; gap: 8px; justify-content: center; width: 100%; }
  .name input { flex: 1 1 220px; font: inherit; padding: 8px 12px; border: 1px solid var(--border-strong); border-radius: var(--r-md); background: var(--surface); color: var(--text-1); }
  .hint { width: 100%; font-size: var(--fs-small); color: var(--text-3); }
  /* 이슈 432: 아래 '최근 폴더' 줄(.row 안쪽 10px)과 같은 왼쪽 줄에 놓는다 */
  .secret { display: flex; gap: 10px; align-items: flex-start; text-align: left; width: 100%; padding: 0 10px; margin-top: 8px; word-break: keep-all; }
  .secret div { display: flex; flex-direction: column; gap: 2px; }
  .secret b { font-weight: 500; font-size: var(--fs-body); }
  .secret span { font-size: var(--fs-small); color: var(--text-2); text-wrap: pretty; }
  .recent { width: 100%; margin-top: 18px; text-align: left; display: flex; flex-direction: column; gap: 2px; }
  .lbl { font-size: var(--fs-small); color: var(--text-3); padding: 0 8px 4px; }
  .row { display: flex; flex-direction: column; gap: 1px; padding: 8px 10px; border-radius: var(--r-md); border: 0; background: none; text-align: left; cursor: pointer; min-width: 0; }
  .row:hover { background: var(--surface-hover); }
  .row span { font-size: var(--fs-tiny); color: var(--text-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .steps { list-style: none; counter-reset: step; margin: 8px 0 0; padding: 0; width: 100%; display: flex; flex-direction: column; gap: 6px; text-align: left; }
  .steps li { counter-increment: step; display: grid; grid-template-columns: 26px 1fr; column-gap: 10px; padding: 6px 4px; word-break: keep-all; }
  .steps li::before { content: counter(step); grid-row: span 2; width: 22px; height: 22px; border-radius: 50%; background: var(--accent-soft); color: var(--accent-text); font-size: var(--fs-small); font-weight: 600; display: grid; place-items: center; }
  .steps b { font-weight: 600; }
  .steps span { color: var(--text-2); font-size: var(--fs-small); text-wrap: pretty; }
</style>
