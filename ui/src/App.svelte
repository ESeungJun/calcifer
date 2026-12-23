<script lang="ts">
  // 창 전체: 왼쪽 목록 · 위쪽 탭 · 고른 탭의 내용(대화·시작 화면·설정). 토스트와 확인 상자.
  import Chat from "./lib/Chat.svelte";
  import Dialog from "./lib/Dialog.svelte";
  import Settings from "./lib/Settings.svelte";
  import Sidebar from "./lib/Sidebar.svelte";
  import StartPane from "./lib/StartPane.svelte";
  import NewMenu from "./lib/NewMenu.svelte";
  import Tabs from "./lib/Tabs.svelte";
  import { SETTINGS, START, ui } from "./lib/store.svelte";
  import { t } from "./i18n/index.svelte";
  import { BLOCKS } from "./lib/escstop";

  ui.init();

  function keys(e: KeyboardEvent) {
    const mod = e.metaKey || e.ctrlKey;
    if (!mod || e.shiftKey || e.altKey) return;
    // 확인 상자·창 상자가 떠 있으면 그 아래 화면을 바꾸지 않는다(이슈 418: 창을 연 채 ⌘W 로 아래 탭이 닫혔다)
    if (document.querySelector(BLOCKS)) return;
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
  <main class="main" class:docked={ui.panelDocked}>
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

<!-- 창이 떠 있는 채 다른 물음으로 바뀌면 새로 그려 초점도 다시 정한다: 앞 물음에서 옮겨 둔 '확인'에 남지 않게 -->
{#key ui.asking}
  {#if ui.asking}
    <Dialog ask label={t("확인")} describedby="ask-text" width={440} onclose={() => ui.answer(false)}>
      <p class="ask-text" id="ask-text">{ui.asking.text}</p>
      <div class="acts">
        <!-- 처음 초점은 '예'에 두지 않는다: 글을 쓰던 중이면 이어 친 Enter·빈칸이 그대로 허락이 된다(이슈 427).
             되돌릴 수 없는 확인(danger)은 '아니오', 나머지는 창 자체 -->
        <!-- 이어서 뜬 창(이슈 397)은 같은 자리에 단추가 있다: 앞 창을 두 번 누른 둘째 클릭은 답으로 치지 않는다 -->
        <button class="btn" type="button" data-first={ui.asking.mode === "danger" || undefined} onclick={(e) => e.detail < 2 && ui.answer(false)}>{ui.asking.no}</button>
        <button class="btn primary" class:danger={ui.asking.mode === "danger"} type="button" onclick={(e) => e.detail < 2 && ui.answer(true)}>{ui.asking.yes}</button>
      </div>
    </Dialog>
  {/if}
{/key}

<style>
  .win { display: flex; height: 100%; }
  .main { flex: 1; display: flex; flex-direction: column; min-width: 0; background: var(--bg); position: relative; }
  /* 오른쪽 패널은 창 맨 위부터 선다(탭 줄과 나란히). 그만큼 자리를 비운다(이슈 483) */
  .main.docked { padding-right: var(--panel-w); }
  .pane { flex: 1; display: flex; flex-direction: column; min-height: 0; }
  .toast {
    position: fixed; left: 50%; bottom: 24px; transform: translateX(-50%); z-index: 60; max-width: min(560px, 90vw);
    padding: 10px 16px; border-radius: var(--r-md); background: var(--primary); color: var(--text-on-primary);
    font-size: var(--fs-small); text-wrap: pretty; overflow-wrap: anywhere;
  }
  .toast.error { background: var(--danger); }
  .ask-text { margin: 0 0 4px; text-wrap: pretty; white-space: pre-line; word-break: keep-all; overflow-wrap: anywhere; }
  .acts { display: flex; justify-content: flex-end; gap: 8px; }
</style>
