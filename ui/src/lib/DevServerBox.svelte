<script lang="ts">
  // 웹페이지 실행 상자(이슈 141): 폴더 package.json 에 개발 서버(dev·start·serve)가 있을 때만 파일 칸 위에 보인다.
  // '켜기'를 누르는 것이 실행 동의다. 그래서 무엇이 도는지(명령과 스크립트 내용)를 단추 위에 먼저 보여 준다.
  // 켜는 중·켜진 동안만 2초마다 상태를 다시 읽는다(꺼지거나 실패하면 멈춤).
  import { api, errText, type DevPlan, type DevStatus } from "../app";
  import { ui } from "./store.svelte";

  let { id, tick }: { id: string; tick: number } = $props();

  let plan = $state<DevPlan | null>(null);
  let st = $state<DevStatus | null>(null);
  let busy = $state(false);

  $effect(() => {
    void tick;
    const at = id;
    api.devPlan(at).then((p) => at === id && (plan = p)).catch(() => (plan = null));
    api.devStatus(at).then((s) => at === id && (st = s)).catch(() => {});
  });

  const live = $derived(st?.state === "starting" || st?.state === "running");
  $effect(() => {
    if (!live) return;
    const at = id;
    const t = setInterval(() => api.devStatus(at).then((s) => at === id && (st = s)).catch(() => {}), 2000);
    return () => clearInterval(t);
  });

  async function start() {
    busy = true;
    st = { state: "starting", url: null, label: plan?.label ?? "", log: [] };
    try {
      st = await api.devStart(id);
    } catch (e) {
      st = null;
      ui.say(errText(e), true);
    } finally {
      busy = false;
    }
  }

  async function stop() {
    await api.devStop(id).catch(() => {});
    st = null;
  }

  async function open() {
    try {
      await api.devOpen(id);
    } catch (e) {
      ui.say(errText(e), true);
    }
  }
</script>

{#if plan}
  <section class="dev" aria-labelledby="dev-title">
    <b id="dev-title">웹페이지 실행</b>
    {#if st?.state === "running"}
      <p class="ok">켜져 있어요.</p>
      {#if st.url}<code class="url">{st.url}</code>{/if}
      <div class="row">
        <button class="btn primary" type="button" onclick={open}>미리보기 열기</button>
        <button class="btn" type="button" onclick={stop}>끄기</button>
      </div>
    {:else if st?.state === "starting"}
      <p>켜는 중이에요. 처음에는 1분쯤 걸릴 수 있어요.</p>
      <div class="row"><button class="btn" type="button" onclick={stop}>그만두기</button></div>
    {:else}
      {#if st?.state === "failed" || st?.state === "stopped"}
        <p class:bad={st.state === "failed"}>{st.state === "failed" ? "켜지 못했어요. 마지막 기록을 확인해 주세요." : "꺼졌어요."}</p>
        {#if st.log.length}<pre class="log">{st.log.slice(-6).join("\n")}</pre>{/if}
      {:else}
        <p>이 폴더의 웹페이지를 켜서 Moru 안에서 미리 볼 수 있어요.</p>
      {/if}
      <p class="cmd">실행할 명령<code>{plan.label}</code><span class="script">({plan.script})</span></p>
      <div class="row">
        <button class="btn primary" type="button" disabled={busy} onclick={start}>{st ? "다시 켜기" : "켜기"}</button>
      </div>
    {/if}
  </section>
{/if}

<style>
  .dev { display: flex; flex-direction: column; gap: 6px; padding: 10px; margin: 2px 0 10px; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--surface); }
  b { color: var(--text-1); font-size: var(--fs-small); }
  p { margin: 0; color: var(--text-2); word-break: keep-all; overflow-wrap: anywhere; line-height: 1.5; }
  .ok { color: var(--success-text); }
  .bad { color: var(--danger-text); }
  .cmd { display: flex; flex-wrap: wrap; align-items: baseline; gap: 4px 6px; color: var(--text-3); }
  .cmd code, .url { font: var(--fs-tiny)/1.4 "SF Mono", Menlo, Consolas, monospace; color: var(--text-1); overflow-wrap: anywhere; min-width: 5em; }
  .script { color: var(--text-3); overflow-wrap: anywhere; min-width: 5em; }
  .log { margin: 0; max-height: 120px; overflow: auto; font: var(--fs-tiny)/1.4 "SF Mono", Menlo, Consolas, monospace; color: var(--text-2); background: var(--bg); border-radius: var(--r-sm); padding: 6px; white-space: pre-wrap; overflow-wrap: anywhere; }
  .row { display: flex; gap: 6px; flex-wrap: wrap; }
  .btn { font-weight: 500; font-size: var(--fs-small); color: var(--text-1); background: var(--bg); border: 1px solid var(--border); border-radius: var(--r-md); padding: 5px 10px; cursor: pointer; }
  .btn:hover { background: var(--surface-hover); }
  .btn.primary { background: var(--primary); color: var(--text-on-primary); border-color: var(--primary); }
  .btn:disabled { opacity: .5; cursor: default; }
  .btn:focus-visible { outline: 2px solid var(--focus); outline-offset: 1px; }
</style>
