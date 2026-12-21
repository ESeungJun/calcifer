<script lang="ts">
  // Node.js 준비를 앱 안에서(이슈 404). Gemini CLI(20 이상)와 웹사이트 대신 조작(18 이상)이 쓴다.
  // 있으면 버전만 보이고, 없거나 낮으면 공식 배포처의 설치 창을 띄우는 단추를 둔다.
  import { api, errText, type Prereq } from "../app";
  import { ui } from "./store.svelte";
  import { t } from "../i18n/index.svelte";

  // recheck: 자기 '다시 확인'을 둘지(설치 칸처럼 바깥에 이미 있으면 끔)
  let { need, status, onrecheck, recheck = true }: { need: number; status: Prereq | null; onrecheck: () => void; recheck?: boolean } = $props();

  let busy = $state(false);
  let msg = $state<{ text: string; err: boolean } | null>(null);
  const ok = $derived(!!status && status.node_major >= need);
  // 상태를 다시 읽으면(다시 확인) 지난 결과 글은 지운다
  let seen: Prereq | null = null;
  $effect(() => {
    if (status !== seen && seen !== null && !busy) msg = null;
    seen = status;
  });

  async function install() {
    busy = true;
    msg = null;
    try {
      msg = { text: await api.nodeInstall(), err: false };
    } catch (e) {
      msg = { text: errText(e), err: true };
    } finally {
      busy = false;
    }
  }
</script>

{#if status}
  <div class="node">
    {#if ok}
      <p>{t("Node.js({v})가 있어요.", { v: status.node ?? "" })}</p>
    {:else}
      <p>{status.node ? t("Node.js 버전({v})이 낮아요. {need} 이상이 필요해요.", { v: status.node, need }) : t("Node.js({need} 이상, AI 도구를 돌리는 프로그램)가 필요해요.", { need })}</p>
      {#if busy}
        <p class="live" role="status"><span class="spin" aria-hidden="true"></span>{t("공식 배포처에서 받고 있어요(1~2분).")}</p>
        <div class="acts"><button class="btn" type="button" onclick={() => api.nodeInstallCancel().catch((e) => ui.say(errText(e), true))}>{t("취소")}</button></div>
      {:else if msg}
        <p class:err={msg.err} role={msg.err ? "alert" : "status"}>{msg.text}</p>
      {/if}
      <div class="acts">
        {#if status.node_installable && msg?.err}
          <button class="btn primary" type="button" disabled={busy} onclick={install}>{t("Node.js 설치하기")}</button>
          <button class="link" type="button" onclick={() => api.openUrl("https://nodejs.org/en/download").catch((e) => ui.say(errText(e), true))}>{t("Node.js 내려받기 페이지")}</button>
        {:else if status.node_installable}
          <button class="btn primary" type="button" disabled={busy} onclick={install}>{t("Node.js 설치하기")}</button>
        {:else}
          <button class="btn" type="button" onclick={() => api.openUrl("https://nodejs.org/en/download").catch((e) => ui.say(errText(e), true))}>{t("Node.js 내려받기 페이지")}</button>
        {/if}
        {#if recheck}<button class="link" type="button" onclick={() => { msg = null; onrecheck(); }}>{t("다시 확인")}</button>{/if}
      </div>
    {/if}
  </div>
{/if}

<style>
  .node { display: flex; flex-direction: column; gap: 6px; word-break: keep-all; }
  p { margin: 0; color: var(--text-2); font-size: var(--fs-small); text-wrap: pretty; }
  .err { color: var(--danger-text); }
  .live { display: flex; align-items: center; gap: 8px; }
  .spin { flex: none; width: 12px; height: 12px; border-radius: 50%; border: 2px solid var(--border-strong); border-top-color: var(--accent); animation: spin .9s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
  @media (prefers-reduced-motion: reduce) { .spin { animation: none; } }
  .acts { display: flex; flex-wrap: wrap; align-items: center; gap: 6px 14px; }
  .btn { display: inline-flex; align-items: center; font-weight: 500; font-size: var(--fs-small); color: var(--text-1); background: var(--surface); border: 1px solid var(--border-strong); border-radius: var(--r-md); padding: 6px 12px; cursor: pointer; white-space: nowrap; }
  .btn.primary { background: var(--primary); color: var(--text-on-primary); border-color: var(--primary); }
  .btn:disabled { opacity: .5; cursor: default; }
  .link { border: 0; background: none; padding: 0; color: var(--accent-text); cursor: pointer; text-decoration: underline; font-size: var(--fs-small); }
</style>
