<script lang="ts">
  // 위쪽 대화 탭(#99). 대화 영역과 같은 면 위에 알약 모양 탭을 놓고 아래 선 하나로 나눈다(2026-12-14 사용자: 폴더 탭 모양은 올드함).
  // 지금 탭만 Tab 키로 멈추고 ←/→ 로 옮겨 다닌다. 닫기는 마우스를 올리거나 지금 탭일 때만 보인다(⌘W 로도 닫힘).
  import { t } from "../i18n/index.svelte";
  import Icon from "./Icon.svelte";
  import StatusIcon from "./StatusIcon.svelte";
  import { SETTINGS, START, ui } from "./store.svelte";

  let bar = $state<HTMLDivElement>();
  let width = $state(1280);
  // 오른쪽 패널을 접어 두었을 때 다시 여는 단추(대화 탭에서만, 패널이 보이는 너비일 때)
  // 좁은 창에서도 열 수 있다(대화 위에 덮어서, 2회차 리뷰)
  const canOpenPanel = $derived(ui.active !== SETTINGS && ui.active !== START && !!ui.active && !ui.panelShown(width));

  function label(key: string): string {
    if (key === SETTINGS) return t("설정");
    if (key === START) return t("새 대화");
    return ui.row(key)?.title ?? t("대화");
  }

  function closeKey(e: KeyboardEvent | MouseEvent, key: string) {
    e.stopPropagation();
    ui.close(key);
  }

  function aux(e: MouseEvent, key: string) {
    if (e.button === 1) closeKey(e, key); // 가운데 버튼으로 닫기
  }

  function key(e: KeyboardEvent, k: string) {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      ui.select(k);
      return;
    }
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    e.preventDefault();
    const i = ui.tabs.indexOf(k);
    const next = ui.tabs[(i + (e.key === "ArrowRight" ? 1 : -1) + ui.tabs.length) % ui.tabs.length];
    ui.select(next);
    queueMicrotask(() => bar?.querySelector<HTMLElement>('[aria-selected="true"]')?.focus());
  }

  // 지금 탭이 보이는 곳으로 끌어온다(탭이 많아 넘칠 때)
  $effect(() => {
    void ui.active;
    queueMicrotask(() => bar?.querySelector('[aria-selected="true"]')?.scrollIntoView?.({ inline: "nearest", block: "nearest" }));
  });

  // 세로 휠로도 가로로 넘긴다
  function wheel(e: WheelEvent) {
    if (!bar || Math.abs(e.deltaY) <= Math.abs(e.deltaX)) return;
    bar.scrollLeft += e.deltaY;
  }
</script>

<svelte:window bind:innerWidth={width} />

<div class="tabs" role="tablist" aria-label={t("열린 대화")} bind:this={bar} onwheel={wheel}>
  {#each ui.tabs as k (k)}
    {@const st = k === SETTINGS || k === START ? "idle" : (ui.row(k)?.status ?? "idle")}
    {@const on = ui.active === k}
    <div class="tab" class:on role="tab" tabindex={on ? 0 : -1} aria-selected={on} title={label(k)}
      onclick={() => ui.select(k)}
      onauxclick={(e) => aux(e, k)}
      onkeydown={(e) => key(e, k)}>
      {#if k === SETTINGS}
        <span class="lead"><Icon name="gear" size={14} /></span>
      {:else if st !== "idle"}
        <span class="lead"><StatusIcon status={st} /></span>
      {/if}
      <span class="t">{label(k)}</span>
      <button class="x" type="button" tabindex="-1" aria-label={t("{name} 탭 닫기", { name: label(k) })} title={t("닫기 (⌘W)")} onclick={(e) => closeKey(e, k)}>
        <Icon name="close" size={12} />
      </button>
    </div>
  {/each}
  <button class="plus" type="button" title={t("새 대화 (⌘N)")} aria-label={t("새 대화")} onclick={() => ui.newChat()}>
    <Icon name="plus" size={15} />
  </button>
  {#if canOpenPanel}
    <button class="panel" type="button" title={t("오른쪽 패널 열기")} aria-label={t("오른쪽 패널 열기")} onclick={() => ui.setPanel(width, true)}>
      <Icon name="panel" size={16} />
    </button>
  {/if}
</div>

<style>
  .tabs {
    height: 44px; flex: none; display: flex; align-items: center; gap: 4px; padding: 0 10px;
    background: var(--bg); border-bottom: 1px solid var(--border); overflow-x: auto; overflow-y: hidden;
    scrollbar-width: none;
  }
  .tab {
    position: relative; display: flex; align-items: center; gap: 7px; height: 30px; max-width: 220px; min-width: 88px; flex: 0 1 auto;
    padding: 0 4px 0 11px; border-radius: var(--r-md); color: var(--text-2);
    font-size: var(--fs-small); white-space: nowrap; cursor: pointer;
    transition: background-color .12s ease, color .12s ease;
  }
  .tab:hover { background: var(--surface-hover); color: var(--text-1); }
  .tab.on { background: var(--surface-selected); color: var(--text-1); font-weight: 500; }
  .tab:focus-visible { outline: 2px solid var(--focus); outline-offset: -2px; }
  .lead { display: inline-grid; place-items: center; flex: none; color: var(--text-3); }
  .tab.on .lead { color: var(--text-2); }
  .t { overflow: hidden; text-overflow: ellipsis; flex: 1; min-width: 0; }
  .x {
    width: 24px; height: 24px; flex: none; border: 0; background: none; color: var(--text-3);
    border-radius: var(--r-sm); display: grid; place-items: center; cursor: pointer; opacity: 0;
    transition: opacity .12s ease;
  }
  .tab:hover .x, .tab.on .x { opacity: 1; }
  .x:hover { background: var(--surface-hover); color: var(--text-1); }
  .tab.on .x:hover { background: var(--bg); }
  .plus {
    width: 30px; height: 30px; flex: none; margin-left: 2px; display: grid; place-items: center;
    color: var(--text-3); border-radius: var(--r-md); border: 0; background: none; cursor: pointer;
  }
  .plus:hover, .panel:hover { background: var(--surface-hover); color: var(--text-1); }
  .panel {
    width: 30px; height: 30px; flex: none; margin-left: auto; position: sticky; right: 0; display: grid; place-items: center;
    color: var(--text-3); border-radius: var(--r-md); border: 0; background: var(--bg); cursor: pointer;
  }
  @media (prefers-reduced-motion: reduce) { .tab, .x { transition: none; } }
</style>
