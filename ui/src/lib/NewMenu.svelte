<script lang="ts">
  // ＋ 메뉴(이슈 432): 바로 폴더 고르기로 가지 않고 무엇을 새로 만들지 먼저 고른다.
  // AI 서비스별 새 대화 · 기록 남기지 않는 대화 · AI 서비스 설정. ⌘N 은 그대로 바로 새 대화다(App.svelte).
  // 단추는 왼쪽 목록·탭 줄에 그대로 두고(각자의 스타일), 메뉴는 App 에 하나만 그린다(`ui.newMenu`).
  // 탭 줄은 넘치는 부분을 가려서(overflow hidden) 메뉴를 단추 자리에 화면 기준(fixed)으로 띄운다.
  import { t } from "../i18n/index.svelte";
  import { svcKind, type ServiceId } from "../app";
  import { ui, NEW_MENU_W } from "./store.svelte";
  import Icon from "./Icon.svelte";
  import { outside } from "./popside";
  import ServiceIcon from "./ServiceIcon.svelte";

  let menuEl = $state<HTMLDivElement>();
  const m = $derived(ui.newMenu);
  const current = $derived(ui.prefs.service ?? "Claude Code");
  const services = $derived(ui.services.length ? ui.services : [{ id: current, name: current }]);

  $effect(() => {
    if (m) queueMicrotask(() => items()[0]?.focus());
  });

  function items(): HTMLElement[] {
    return [...(menuEl?.querySelectorAll<HTMLElement>("[role=menuitem]") ?? [])];
  }

  function key(e: KeyboardEvent) {
    const list = items();
    const at = list.indexOf(document.activeElement as HTMLElement);
    const go = (i: number) => list[(i + list.length) % list.length]?.focus();
    if (e.key === "ArrowDown") go(at + 1);
    else if (e.key === "ArrowUp") go(at - 1);
    else if (e.key === "Home") go(0);
    else if (e.key === "End") go(list.length - 1);
    else if (e.key === "Escape") ui.closeNewMenu(true);
    else if (e.key === "Tab") ui.closeNewMenu(false);
    else return;
    e.preventDefault();
    e.stopPropagation();
  }

  function chat(service: ServiceId) {
    ui.closeNewMenu(false);
    if (service !== current) {
      ui.setPref("service", service);
      ui.setPref("model", null);
    }
    ui.openStart(null, { secret: false });
  }
</script>

<svelte:window
  onclick={(e) => { if (m && outside(e, ".newmenu, [data-newmenu]")) ui.closeNewMenu(false); }}
  onresize={() => ui.closeNewMenu(false)}
/>

{#if m}
  <!-- svelte-ignore a11y_interactive_supports_focus -->
  <div bind:this={menuEl} class="newmenu" role="menu" tabindex="-1" aria-label={t("새로 만들기")}
    style="top: {m.top}px; left: {m.left}px; width: {NEW_MENU_W}px" onkeydown={key}>
    <div class="head">{t("새 대화")}</div>
    {#each services as s (s.id)}
      <button type="button" role="menuitem" class="item" onclick={() => chat(s.id)}>
        <span class="lead" aria-hidden="true"><ServiceIcon kind={svcKind(s.id)} size={16} /></span>
        <span class="name">{s.name}</span>
        {#if s.id === current}<span class="kbd" title={t("지금 기본 서비스")}>⌘N</span>{/if}
      </button>
    {/each}
    <hr />
    <button type="button" role="menuitem" class="item two" onclick={() => { ui.closeNewMenu(false); ui.openStart(null, { secret: true }); }}>
      <span class="lead" aria-hidden="true"><Icon name="lock" size={16} /></span>
      <span class="name">{t("기록 남기지 않는 대화")}<small>{t("저장하지 않고 기억에도 쓰지 않아요")}</small></span>
    </button>
    <hr />
    <button type="button" role="menuitem" class="item" onclick={() => { ui.closeNewMenu(false); ui.openSettings("general"); }}>
      <span class="lead" aria-hidden="true"><Icon name="gear" size={16} /></span>
      <span class="name">{t("AI 서비스 설정…")}</span>
    </button>
  </div>
{/if}

<style>
  .newmenu {
    position: fixed; z-index: 30; display: flex; flex-direction: column; padding: 4px;
    background: var(--surface); border: 1px solid var(--border-strong); border-radius: var(--r-md);
    max-width: calc(100vw - 16px); word-break: keep-all; box-shadow: var(--shadow-pop);
  }
  .head { font-size: var(--fs-tiny); color: var(--text-3); padding: 6px 10px 4px; }
  .item {
    display: flex; align-items: center; gap: 10px; width: 100%; padding: 7px 10px; border: 0; background: none;
    border-radius: var(--r-sm); text-align: left; cursor: pointer; color: var(--text-1); font: inherit; font-size: var(--fs-small);
  }
  .item:hover, .item:focus-visible { background: var(--surface-hover); outline: none; }
  .lead { flex: none; width: 18px; height: 18px; display: inline-flex; align-items: center; justify-content: center; color: var(--text-2); }
  .name { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 1px; }
  .name small { font-size: var(--fs-tiny); color: var(--text-3); }
  .kbd { flex: none; font-size: var(--fs-tiny); color: var(--text-3); }
  hr { border: 0; border-top: 1px solid var(--border); margin: 4px 6px; }
</style>
