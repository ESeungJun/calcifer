<script lang="ts">
  // GitHub 로그인을 앱 안에서(이슈 404). gh 의 브라우저 로그인: 한 번 쓰는 코드를 보여 주고 GitHub 로그인 창을 연다.
  // 사용자가 브라우저에서 코드를 넣으면 엔진이 끝을 알리고(gh-login 이벤트) ondone 으로 다시 불러온다.
  import { onDestroy } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { api, errText, type GhEvent } from "../app";
  import { copyText } from "./clipboard";
  import { ui } from "./store.svelte";
  import { t } from "../i18n/index.svelte";

  // busy: 코드를 받거나 보이는 동안 true(바깥 설명을 숨기게)
  let { ondone = () => {}, busy = $bindable(false) }: { ondone?: () => void; busy?: boolean } = $props();

  let phase = $state<"idle" | "waiting" | "code">("idle");
  let code = $state("");
  let url = $state("");
  let msg = $state<{ text: string; err: boolean } | null>(null);
  let copied = $state(false);
  $effect(() => {
    busy = phase !== "idle";
  });

  function onEvent(e: GhEvent) {
    if (e.kind === "code") {
      phase = "code";
      code = e.code;
      url = e.url;
      return;
    }
    phase = "idle";
    code = "";
    msg = e.ok ? null : { text: e.message, err: !e.cancelled };
    if (e.ok) {
      ui.say(e.message);
      ondone();
    }
  }

  // 구독이 끝나기 전에 사라지면 그 자리에서 푼다
  let off: (() => void) | null = null;
  let gone = false;
  listen<GhEvent>("gh-login", (e) => onEvent(e.payload))
    .then((f) => (gone ? f() : (off = f)))
    .catch(() => {});
  onDestroy(() => {
    gone = true;
    off?.();
  });
  // 다른 곳에서 시작한 로그인이 돌고 있으면 그 코드를 이어 보인다
  api.ghLoginState().then((e) => { if (e?.kind === "code") onEvent(e); }).catch(() => {});

  async function start() {
    msg = null;
    phase = "waiting";
    try {
      const now = await api.ghLoginStart();
      if (now?.kind === "code") onEvent(now); // 이미 도는 로그인
    } catch (e) {
      phase = "idle";
      msg = { text: errText(e), err: true };
    }
  }

  // 코드를 먼저 복사해 두고 로그인 창을 연다(붙여 넣기만 하면 되게)
  async function openPage() {
    if (await copyText(code)) {
      copied = true;
      setTimeout(() => (copied = false), 1500);
    }
    api.openUrl(url).catch((e) => ui.say(errText(e), true));
  }
</script>

<div class="gh">
  {#if phase === "code"}
    <p>{t("아래 코드를 GitHub 창에 입력하고, 다음 화면에서 'Authorize github'를 눌러 주세요. 끝나면 저절로 바뀌어요.")}</p>
    <div class="code" aria-label={t("GitHub 로그인 코드")}>{code}</div>
    <div class="acts">
      <button class="btn primary" type="button" onclick={openPage}>{copied ? t("복사했어요") : t("코드 복사하고 로그인 창 열기")}</button>
      <button class="link" type="button" onclick={() => api.ghLoginCancel().catch((e) => ui.say(errText(e), true))}>{t("취소")}</button>
    </div>
  {:else if phase === "waiting"}
    <p class="live" role="status"><span class="spin" aria-hidden="true"></span>{t("로그인 코드를 받는 중이에요.")}</p>
    <div class="acts"><button class="link" type="button" onclick={() => api.ghLoginCancel().catch((e) => ui.say(errText(e), true))}>{t("취소")}</button></div>
  {:else}
    {#if msg}<p class:err={msg.err} role={msg.err ? "alert" : "status"}>{msg.text}</p>{/if}
    <div class="acts"><button class="btn primary" type="button" onclick={start}>{t("GitHub 로그인")}</button></div>
  {/if}
</div>

<style>
  .gh { display: flex; flex-direction: column; gap: 8px; word-break: keep-all; }
  p { margin: 0; color: var(--text-2); font-size: var(--fs-small); text-wrap: pretty; }
  .err { color: var(--danger-text); }
  .code { align-self: flex-start; padding: 6px 12px; border-radius: var(--r-md); background: var(--surface-hover); color: var(--text-1); font: 600 18px/1.3 "SF Mono", Menlo, monospace; letter-spacing: .08em; user-select: all; }
  .live { display: flex; align-items: center; gap: 8px; }
  .spin { flex: none; width: 12px; height: 12px; border-radius: 50%; border: 2px solid var(--border-strong); border-top-color: var(--accent); animation: spin .9s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
  @media (prefers-reduced-motion: reduce) { .spin { animation: none; } }
  .acts { display: flex; flex-wrap: wrap; align-items: center; gap: 6px 14px; }
  .btn { display: inline-flex; align-items: center; font-weight: 500; font-size: var(--fs-small); color: var(--text-1); background: var(--surface); border: 1px solid var(--border-strong); border-radius: var(--r-md); padding: 6px 12px; cursor: pointer; white-space: nowrap; }
  .btn.primary { background: var(--primary); color: var(--text-on-primary); border-color: var(--primary); }
  .link { border: 0; background: none; padding: 0; color: var(--accent-text); cursor: pointer; text-decoration: underline; font-size: var(--fs-small); }
</style>
