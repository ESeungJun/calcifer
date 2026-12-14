<script lang="ts">
  // AI 프로그램 설치·로그인을 앱 안에서(이슈 124). 입력창 위 안내 띠와 설정 › 일반이 함께 쓴다.
  import { listen } from "@tauri-apps/api/event";
  import { api, errText, type LoginMsg, type Readiness, type ServiceId } from "../app";
  import { ui } from "./store.svelte";

  let { service, ready, onready }: { service: ServiceId; ready: Readiness | "checking" | null; onready: (r: Readiness) => void } = $props();

  let phase = $state<"idle" | "installing" | "logging">("idle");
  let msg = $state("");
  let failed = $state(false);
  let url = $state<string | null>(null);
  let needCode = $state(false);
  let code = $state("");
  const info = $derived(ui.services.find((s) => s.id === service));

  $effect(() => {
    const s = service;
    let off: (() => void) | undefined;
    let alive = true;
    listen<LoginMsg>("login", (e) => {
      if (e.payload.service === s) onLogin(e.payload);
    })
      .then((u) => (alive ? (off = u) : u()))
      .catch(() => {});
    return () => {
      alive = false;
      off?.();
    };
  });

  async function recheck(): Promise<Readiness> {
    const r = await api.readiness(service).catch(() => "unknown" as Readiness);
    onready(r);
    return r;
  }

  async function install() {
    phase = "installing";
    failed = false;
    msg = "";
    try {
      msg = await api.installService(service);
      if ((await recheck()) === "logged_out") msg += " 이제 로그인해 주세요.";
    } catch (e) {
      failed = true;
      msg = errText(e);
    }
    phase = "idle";
  }

  async function login() {
    phase = "logging";
    failed = false;
    msg = "";
    url = null;
    needCode = false;
    code = "";
    try {
      await api.loginStart(service);
    } catch (e) {
      phase = "idle";
      failed = true;
      msg = errText(e);
    }
  }

  function onLogin(m: LoginMsg) {
    if (m.kind === "url") url = m.url;
    else if (m.kind === "need_code") needCode = true;
    else {
      phase = "idle";
      needCode = false;
      failed = !m.ok;
      msg = m.message;
      if (m.ok) recheck();
    }
  }

  function sendCode() {
    const c = code.trim();
    if (!c) return;
    api.loginCode(service, c).catch(() => {});
    code = "";
    msg = "코드를 넣었어요. 확인하는 중이에요.";
  }
</script>

<div class="setup">
  {#if phase === "installing"}
    <p class="live" role="status"><span class="spin" aria-hidden="true"></span>{service} 를 설치하는 중이에요. 1~2분 걸릴 수 있어요.</p>
  {:else if phase === "logging"}
    <p class="live" role="status"><span class="spin" aria-hidden="true"></span>브라우저에서 로그인을 마쳐 주세요. 끝나면 여기가 저절로 바뀌어요.</p>
    {#if msg}<p>{msg}</p>{/if}
    {#if needCode}
      <form class="code" onsubmit={(e) => { e.preventDefault(); sendCode(); }}>
        <input aria-label="로그인 코드" placeholder="브라우저에 나온 코드를 붙여 넣어 주세요" bind:value={code} autocomplete="off" spellcheck="false" />
        <button class="btn" type="submit" disabled={!code.trim()}>코드 넣기</button>
      </form>
    {/if}
    <div class="acts">
      {#if url}<button class="link" type="button" onclick={() => api.openUrl(url!)}>브라우저가 안 열리면 로그인 주소 열기</button>{/if}
      <button class="link" type="button" onclick={() => api.loginCancel(service)}>취소</button>
    </div>
  {:else}
    {#if msg}<p class:err={failed} role={failed ? "alert" : "status"}>{msg}</p>{/if}
    {#if ready === "missing" || ready === "logged_out"}
      <div class="acts">
        {#if ready === "missing"}
          <button class="btn primary" type="button" onclick={install}>{failed ? "다시 설치하기" : "설치하기"}</button>
        {:else}
          <button class="btn primary" type="button" onclick={login}>{failed ? "다시 로그인하기" : "로그인하기"}</button>
        {/if}
        {#if info}<button class="link" type="button" onclick={() => api.openUrl(info.guide)}>직접 {ready === "missing" ? "설치" : "로그인"}하는 방법</button>{/if}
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
  .btn { display: inline-flex; align-items: center; font-weight: 500; font-size: var(--fs-small); color: var(--text-1); background: var(--surface); border: 1px solid var(--border-strong); border-radius: var(--r-md); padding: 6px 12px; cursor: pointer; white-space: nowrap; }
  .btn.primary { background: var(--primary); color: var(--text-on-primary); border-color: var(--primary); }
  .btn:disabled { opacity: .5; cursor: default; }
  .link { border: 0; background: none; padding: 0; color: var(--accent-text); cursor: pointer; text-decoration: underline; font-size: var(--fs-small); }
</style>
