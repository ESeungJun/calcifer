<script lang="ts">
  // 창 전체: 왼쪽 목록 · 위쪽 탭 · 고른 탭의 내용(대화·시작 화면·설정). 토스트와 확인 상자.
  import Chat from "./lib/Chat.svelte";
  import Settings from "./lib/Settings.svelte";
  import Sidebar from "./lib/Sidebar.svelte";
  import StartPane from "./lib/StartPane.svelte";
  import NewMenu from "./lib/NewMenu.svelte";
  import Tabs from "./lib/Tabs.svelte";
  import { SETTINGS, START, ui } from "./lib/store.svelte";
  import { t } from "./i18n/index.svelte";
  import { OVERLAY } from "./lib/escstop";

  ui.init();

  function keys(e: KeyboardEvent) {
    const mod = e.metaKey || e.ctrlKey;
    if (!mod || e.shiftKey || e.altKey) return;
    // 확인 상자·창 상자가 떠 있으면 그 아래 화면을 바꾸지 않는다(이슈 418: 창을 연 채 ⌘W 로 아래 탭이 닫혔다)
    if (document.querySelector(OVERLAY)) return;
    // 글자(key)로 보고, 한글 입력처럼 영문 글자가 아닐 때만 글쇠 자리(code)로 대신한다.
    // 자리를 먼저 보면 AZERTY 의 ⌘Z 가 ⌘W 로 잡혀 탭이 닫힌다(이슈 418 2회차)
    const latin = /^[a-z,]$/i.test(e.key);
    const key = latin ? e.key.toLowerCase() : e.code === "KeyN" ? "n" : e.code === "KeyW" ? "w" : e.code === "Comma" ? "," : "";
    if (key === "n") {
      e.preventDefault();
      ui.newChat();
    } else if (key === ",") {
      e.preventDefault();
      ui.openSettings();
    } else if (key === "w" && ui.active) {
      e.preventDefault();
      ui.close(ui.active);
    }
  }
</script>

<svelte:window onkeydown={keys} />

<div class="win">
  <Sidebar />
  <main class="main">
    <!-- 설정은 창 안 전체 페이지라 탭 줄을 숨긴다(이슈 322) -->
    {#if ui.active !== SETTINGS}<Tabs />{/if}
    <div class="pane">
      {#if ui.active === SETTINGS}
        <Settings />
      {:else if ui.active === START || !ui.active}
        <StartPane />
      {:else}
        {#key ui.active}
          <Chat id={ui.active} />
        {/key}
      {/if}
    </div>
  </main>
</div>

<NewMenu />

{#if ui.guiding}
  {#await import("./lib/FolderBox.svelte") then m}
    <m.default id={ui.guiding} onclose={() => (ui.guiding = null)} />
  {/await}
{/if}
{#if ui.packing}
  {#await import("./lib/PackBox.svelte") then m}
    <m.default id={ui.packing.id} onclose={() => (ui.packing = null)} />
  {/await}
{/if}
{#if ui.teaming}
  {#await import("./lib/TeamBox.svelte") then m}
    <m.default id={ui.teaming} onclose={() => (ui.teaming = null)} />
  {/await}
{/if}
{#if ui.branching}
  {#await import("./lib/BranchBox.svelte") then m}
    <m.default id={ui.branching.id} text={ui.branching.text} meta={ui.branching.meta} onclose={() => (ui.branching = null)} />
  {/await}
{/if}
{#if ui.importing}
  {#await import("./lib/ImportBox.svelte") then m}
    <m.default id={ui.importing.id} onclose={() => (ui.importing = null)} />
  {/await}
{/if}
{#if ui.merging}
  {#await import("./lib/MergeBox.svelte") then m}
    <m.default id={ui.merging.id} onclose={() => (ui.merging = null)} />
  {/await}
{/if}
{#if ui.scheduling}
  {#await import("./lib/ScheduleBox.svelte") then m}
    <m.default id={ui.scheduling.id} text={ui.scheduling.text} onclose={() => (ui.scheduling = null)} />
  {/await}
{/if}
{#if ui.sharing}
  {#await import("./lib/ShareBox.svelte") then m}
    <m.default id={ui.sharing} onclose={() => (ui.sharing = null)} />
  {/await}
{/if}
{#if ui.clouding}
  {#await import("./lib/CloudBox.svelte") then m}
    <m.default id={ui.clouding} onclose={() => (ui.clouding = null)} />
  {/await}
{/if}
{#if ui.lanning}
  {#await import("./lib/LanBox.svelte") then m}
    <m.default id={ui.lanning} onclose={() => (ui.lanning = null)} />
  {/await}
{/if}

{#if ui.toast}
  <div class="toast" class:error={ui.toast.error} role={ui.toast.error ? "alert" : "status"}>{ui.toast.text}</div>
{/if}

{#if ui.asking}
  <div class="veil" role="presentation" onclick={() => ui.answer(false)}>
    <div class="ask" role="alertdialog" aria-modal="true" aria-label={t("확인")} tabindex="-1"
      onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.key === "Escape" && ui.answer(false)}>
      <p>{ui.asking.text}</p>
      <div class="acts">
        <!-- 사용자가 누르지 않았는데 뜬 창(safe)은 Enter·Space 가 '아니오'로 가게 한다(이슈 390 코드 리뷰) -->
        <!-- svelte-ignore a11y_autofocus -->
        <button class="btn" type="button" autofocus={!!ui.asking.safe} onclick={() => ui.answer(false)}>{ui.asking.no}</button>
        <!-- svelte-ignore a11y_autofocus -->
        <button class="btn primary" type="button" autofocus={!ui.asking.safe} onclick={() => ui.answer(true)}>{ui.asking.yes}</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .win { display: flex; height: 100%; }
  .main { flex: 1; display: flex; flex-direction: column; min-width: 0; background: var(--bg); }
  .pane { flex: 1; display: flex; flex-direction: column; min-height: 0; }
  .toast {
    position: fixed; left: 50%; bottom: 24px; transform: translateX(-50%); z-index: 60; max-width: min(560px, 90vw);
    padding: 10px 16px; border-radius: var(--r-md); background: var(--primary); color: var(--text-on-primary);
    font-size: var(--fs-small); text-wrap: pretty; overflow-wrap: anywhere;
  }
  .toast.error { background: var(--danger); }
  .veil { position: fixed; inset: 0; z-index: 55; display: grid; place-items: center; background: color-mix(in srgb, var(--text-1) 35%, transparent); }
  .ask { width: min(440px, 90vw); background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-lg); padding: 18px 20px; }
  .ask p { margin: 0 0 14px; text-wrap: pretty; white-space: pre-line; word-break: keep-all; }
  .acts { display: flex; justify-content: flex-end; gap: 8px; }
  .btn { font-weight: 500; font-size: var(--fs-small); color: var(--text-1); background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-md); padding: 8px 12px; cursor: pointer; }
  .btn.primary { background: var(--primary); color: var(--text-on-primary); border-color: var(--primary); }
</style>
