<script lang="ts">
  // AI 프로그램 설치·로그인을 앱 안에서(이슈 124). 입력창 위 안내 띠와 설정 › 일반이 함께 쓴다.
  // 진행 상태는 엔진이 서비스마다 하나만 두고(ui.setup), 이 부품은 그것을 보이기만 한다. 탭을 옮겨 다시 생겨도 이어진다.
  import { tick } from "svelte";
  import { api, codeOk, IDLE_SETUP, setupKey, type Readiness, type ServiceId } from "../app";
  import { ui } from "./store.svelte";
  import { t } from "../i18n/index.svelte";

  // recheck: 자기 '다시 확인'을 둘지(설정은 위쪽에 하나가 이미 있어 끔)
  // account: 더한 계정 id(이슈 252). 그 계정 폴더로 로그인한다. 설치는 서비스마다 하나라 계정 줄에서는 쓰지 않는다
  let { service, account = null, ready, onready, recheck: showRecheck = true }: { service: ServiceId; account?: string | null; ready: Readiness | "checking" | null; onready: (r: Readiness) => void; recheck?: boolean } = $props();

  // 설치 전에는 서비스 자리(설치 진행은 서비스마다 하나), 설치 뒤에는 그 계정의 로그인 자리를 본다
  const key = $derived(setupKey(service, ready === "missing" ? null : account));
  const st = $derived(ui.setup[key] ?? IDLE_SETUP);
  const info = $derived(ui.services.find((s) => s.id === service));
  const gemini = $derived(service === "Gemini CLI");
  let code = $state("");
  let sentCode = $state(false);
  let now = $state(Date.now() / 1000);
  let mainBtn = $state<HTMLButtonElement>();
  let cancelBtn = $state<HTMLButtonElement>();
  let codeBox = $state<HTMLInputElement>();

  // 붙을 때 지금 상태를 먼저 읽는다(다른 화면에서 시작한 설치·로그인 이어 보기)
  $effect(() => {
    const s = service;
    const a = account;
    const k = key;
    // 읽는 사이 이 화면에서 막 시작한 일은 덮지 않는다
    api.setupState(s, a).then((v) => {
      const cur = ui.setup[k];
      if (v && v.seq > (cur?.seq ?? 0) && (v.phase !== "idle" || (cur?.phase ?? "idle") === "idle")) ui.setup[k] = v;
    }).catch(() => {});
  });

  // 일이 끝나면 준비 상태를 다시 보고, 포커스를 다음 할 일로 옮긴다
  let was: string = "idle";
  $effect(() => {
    const p = st.phase;
    const prev = was;
    was = p;
    if (prev === p) return;
    if (p === "idle") {
      sentCode = false;
      api.readiness(service, account).catch(() => "unknown" as Readiness).then(async (r) => {
        onready(r);
        await tick();
        mainBtn?.focus();
      });
    } else tick().then(() => cancelBtn?.focus());
  });

  $effect(() => {
    if (st.need_code) tick().then(() => codeBox?.focus());
  });

  // 오래 걸리면 안내를 더하려고 시계를 돌린다(일하는 동안만)
  $effect(() => {
    if (st.phase === "idle") return;
    const timer = setInterval(() => (now = Date.now() / 1000), 10_000);
    return () => clearInterval(timer);
  });
  const slow = $derived(st.phase !== "idle" && st.started > 0 && now - st.started > 120);

  async function recheck() {
    onready(await api.readiness(service, account).catch(() => "unknown" as Readiness));
  }

  // 누르자마자 보이게 화면에서 먼저 바꾼다. 순번은 그대로 두어 엔진 이벤트가 이어서 덮는다
  function install() {
    ui.setup[key] = { ...IDLE_SETUP, phase: "installing", job: "install", step: t("준비하는 중이에요"), started: Date.now() / 1000, seq: st.seq };
    api.installService(service).catch(() => (ui.setup[key] = { ...IDLE_SETUP, job: "install", failed: true, message: t("설치를 시작하지 못했어요. 다시 눌러 주세요."), seq: st.seq }));
  }

  function login() {
    code = "";
    ui.setup[key] = { ...IDLE_SETUP, phase: "logging", job: "login", started: Date.now() / 1000, seq: st.seq };
    api.loginStart(service, account).catch(() => (ui.setup[key] = { ...IDLE_SETUP, job: "login", failed: true, message: t("로그인을 시작하지 못했어요. 다시 눌러 주세요."), seq: st.seq }));
  }

  // 끝난 일의 문구는 지금 단계와 맞을 때만(터미널에서 따로 설치·로그인해 단계가 바뀌면 숨김 — 2회차 리뷰)
  // 설치 실패는 아직 설치 전일 때, 설치 성공은 로그인 전일 때, 로그인 실패·취소는 아직 로그인 전일 때
  const showMsg = $derived.by(() => {
    if (!st.message) return false;
    if (st.job === "install") return st.failed || st.cancelled ? ready === "missing" : ready === "logged_out";
    if (st.job === "login") return (st.failed || st.cancelled) && ready === "logged_out"; // 성공은 알림으로
    return true;
  });
  const failedHere = $derived(st.failed && showMsg);

  function sendCode() {
    if (!codeOk(code)) return;
    api.loginCode(service, code.trim(), account).catch(() => {});
    code = "";
    sentCode = true; // 코드 칸은 엔진이 넘긴 뒤(CodeSent) 닫힌다
  }

  function onKey(e: KeyboardEvent) {
    if (e.key !== "Escape" || st.phase === "idle") return;
    e.stopPropagation();
    if (st.phase === "logging") api.loginCancel(service, account);
    else if (canCancel) api.installCancel(service);
  }

  // 설치 단계에 들어가면 끊지 않는다(반쯤 설치된 채로 남아서). 받는 동안만 취소할 수 있다
  const canCancel = $derived(st.phase === "installing" && st.cancellable === true);
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="setup" onkeydown={onKey}>
  {#if st.phase === "installing"}
    <p class="live" role="status"><span class="spin" aria-hidden="true"></span>{t("{step}. 1~2분 걸릴 수 있어요.", { step: st.step || t("설치하는 중이에요") })}</p>
    {#if slow}<p>{t("인터넷이 느리면 더 걸릴 수 있어요. 창을 닫지 말고 기다려 주세요.")}</p>{/if}
    {#if canCancel}<div class="acts"><button class="link" type="button" bind:this={cancelBtn} onclick={() => api.installCancel(service)}>{t("취소")}</button></div>{/if}
  {:else if st.phase === "logging"}
    <p class="live" role="status"><span class="spin" aria-hidden="true"></span>{t("브라우저에서 로그인을 마쳐 주세요. 끝나면 여기가 저절로 바뀌어요.")}</p>
    {#if st.url}<p>{t("브라우저를 닫았다면 '로그인 창 다시 열기'를 눌러 주세요.")}</p>{/if}
    {#if st.need_code}
      <p class:err={st.code_wrong}>{st.code_wrong ? t("코드가 맞지 않아요. 브라우저에서 다시 복사해 붙여 넣어 주세요.") : t("브라우저에 코드가 보이면 여기에 붙여 넣어 주세요. 코드가 안 보이면 그대로 기다리면 돼요.")}</p>
      <form class="code" onsubmit={(e) => { e.preventDefault(); sendCode(); }}>
        <input aria-label={t("로그인 코드")} placeholder={t("로그인 코드")} bind:this={codeBox} bind:value={code} autocomplete="off" spellcheck="false" />
        <button class="btn" type="submit" disabled={!codeOk(code)}>{t("코드 넣기")}</button>
      </form>
    {:else if sentCode}
      <p role="status">{t("코드를 넣었어요. 확인하는 중이에요.")}</p>
    {/if}
    <div class="acts">
      {#if st.url}<button class="link" type="button" onclick={() => api.openUrl(st.url!)}>{t("로그인 창 다시 열기")}</button>{/if}
      <button class="link" type="button" bind:this={cancelBtn} onclick={() => api.loginCancel(service, account)}>{t("취소")}</button>
    </div>
  {:else}
    {#if showMsg}
      <p class:err={st.failed} role={st.failed ? "alert" : "status"}>{st.message}</p>
      {#if st.detail}<details><summary>{t("자세히")}</summary><code>{st.detail}</code></details>{/if}
    {:else if gemini && ready === "missing"}
      <p>{t("Gemini CLI 는 터미널에서 설치해요. Node.js 20 이상을 깐 뒤 아래 명령을 실행하고 '다시 확인'을 눌러 주세요.")}</p>
      <code class="cmd">npm install -g @google/gemini-cli</code>
    {:else if gemini && ready === "logged_out"}
      <p>{t("API 키를 넣거나, 터미널에서 'gemini' 를 한 번 실행해 구글 계정으로 로그인해 주세요. Gemini CLI 에서 구글 로그인을 골라 두었으면 키보다 그 로그인이 먼저 쓰여요. 끝나면 '다시 확인'을 눌러 주세요.")}</p>
    {:else if ready === "missing"}
      <p>{t("'설치하기'를 누르면 Calcifer 가 공식 배포처에서 받아 설치해요(1~2분).")}</p>
    {:else if ready === "logged_out"}
      <p>{t("'로그인하기'를 누르면 브라우저에서 로그인 창이 열려요.")}</p>
    {/if}
    {#if gemini && (ready === "missing" || ready === "logged_out")}
      <!-- Gemini CLI 는 앱 안 설치·로그인이 없다(이슈 253): 안내와 키 넣기로 보낸다 -->
      <div class="acts">
        {#if ready === "logged_out"}
          <button class="btn primary" type="button" bind:this={mainBtn} onclick={() => ui.openSettings("usage")}>{t("API 키 넣기")}</button>
        {/if}
        {#if info}<button class="link" type="button" onclick={() => api.openUrl(info.guide)}>{ready === "missing" ? t("설치 안내 보기") : t("로그인 안내 보기")}</button>{/if}
        {#if showRecheck}<button class="link" type="button" onclick={recheck}>{t("다시 확인")}</button>{/if}
      </div>
    {:else if ready === "missing" || ready === "logged_out"}
      <div class="acts">
        {#if ready === "missing"}
          <button class="btn primary" type="button" bind:this={mainBtn} onclick={install}>{failedHere ? t("다시 설치하기") : t("설치하기")}</button>
        {:else}
          <button class="btn primary" type="button" bind:this={mainBtn} onclick={login}>{failedHere ? t("다시 로그인하기") : t("로그인하기")}</button>
        {/if}
        {#if info}<button class="link" type="button" onclick={() => api.openUrl(info.guide)}>{ready === "missing" ? t("직접 설치하는 방법") : t("직접 로그인하는 방법")}</button>{/if}
        {#if showRecheck}<button class="link" type="button" onclick={recheck}>{t("다시 확인")}</button>{/if}
      </div>
    {/if}
  {/if}
</div>

<style>
  .setup { display: flex; flex-direction: column; gap: 6px; width: 100%; font-size: var(--fs-small); word-break: keep-all; }
  p { margin: 0; color: var(--text-2); text-wrap: pretty; }
  .err { color: var(--danger-text); }
  .live { display: flex; align-items: center; gap: 8px; color: var(--text-1); }
  .spin { flex: none; width: 12px; height: 12px; border-radius: 50%; border: 2px solid var(--border-strong); border-top-color: var(--accent); animation: spin .9s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
  @media (prefers-reduced-motion: reduce) { .spin { animation: none; } }
  .acts { display: flex; flex-wrap: wrap; align-items: center; gap: 6px 14px; }
  .code { display: flex; gap: 6px; flex-wrap: wrap; }
  .code input { flex: 1 1 14em; min-width: 0; padding: 6px 10px; border: 1px solid var(--border-strong); border-radius: var(--r-md); background: var(--surface); color: var(--text-1); font: inherit; }
  details { color: var(--text-3); }
  .cmd { align-self: flex-start; padding: 4px 8px; border-radius: var(--r-sm); background: var(--surface-hover); color: var(--text-1); font-size: var(--fs-small); overflow-wrap: anywhere; user-select: all; }
  details code { display: block; margin-top: 4px; font: var(--fs-tiny)/1.5 "SF Mono", Menlo, monospace; overflow-wrap: anywhere; }
  .btn { display: inline-flex; align-items: center; font-weight: 500; font-size: var(--fs-small); color: var(--text-1); background: var(--surface); border: 1px solid var(--border-strong); border-radius: var(--r-md); padding: 6px 12px; cursor: pointer; white-space: nowrap; }
  .btn.primary { background: var(--primary); color: var(--text-on-primary); border-color: var(--primary); }
  .btn:disabled { opacity: .5; cursor: default; }
  .link { border: 0; background: none; padding: 0; color: var(--accent-text); cursor: pointer; text-decoration: underline; font-size: var(--fs-small); }
</style>
