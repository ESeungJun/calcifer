<script lang="ts">
  // 위쪽 대화 탭(#99). 지금 폴더의 대화 탭만 보이고(맨 앞에 폴더 이름), 탭마다 앞 아이콘과 이웃 탭 사이 선이 있다(이슈 322). 설정은 탭이 아니다.
  // 대화 영역과 같은 면 위에 알약 모양 탭을 놓고 아래 선 하나로 나눈다(2026-12-14 사용자: 폴더 탭 모양은 올드함).
  // 지금 탭만 Tab 키로 멈추고 ←/→ 로 옮겨 다닌다. 닫기는 마우스를 올리거나 지금 탭일 때만 보인다(⌘W 로도 닫힘).
  import { t } from "../i18n/index.svelte";
  import Icon from "./Icon.svelte";
  import StatusIcon from "./StatusIcon.svelte";
  import { shownStatus } from "../app";
  import { SETTINGS, START, ui, homeOf } from "./store.svelte";

  let bar = $state<HTMLDivElement>();
  let plusBtn = $state<HTMLButtonElement>();
  let width = $state(1280);
  // 오른쪽 패널을 접어 두었을 때 다시 여는 단추(대화 탭에서만, 패널이 보이는 너비일 때)
  // 좁은 창에서도 열 수 있다(대화 위에 덮어서, 2회차 리뷰)
  const canOpenPanel = $derived(ui.active !== SETTINGS && ui.active !== START && !!ui.active && !ui.panelShown(width));
  const folderName = $derived.by(() => {
    const r = ui.tabFolder ? ui.rows.find((r) => homeOf(r) === ui.tabFolder) : undefined;
    return r ? (r.origin_name ?? r.folder_name) : "";
  });
  const folderRepo = $derived(!!ui.tabFolder && ui.rows.some((r) => homeOf(r) === ui.tabFolder && r.repo));

  function label(key: string): string {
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
    const tabs = ui.shownTabs;
    const i = tabs.indexOf(k);
    const next = tabs[(i + (e.key === "ArrowRight" ? 1 : -1) + tabs.length) % tabs.length];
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
  {#if folderName}
    <span class="where" title={t("이 폴더에서 연 대화만 보여요. 다른 폴더의 탭은 왼쪽 목록에서 그 폴더의 대화를 누르면 보여요.")}><Icon name={folderRepo ? "repo" : "folder"} size={14} /><span class="wn">{folderName}</span></span>
  {/if}
  {#each ui.shownTabs as k (k)}
    {@const row = k === START ? undefined : ui.row(k)}
    {@const st = row ? shownStatus(row) : "idle"}
    {@const on = ui.active === k}
    <div class="tab" class:on role="tab" tabindex={on ? 0 : -1} aria-selected={on} title={label(k)}
      onclick={() => ui.select(k)}
      onauxclick={(e) => aux(e, k)}
      onkeydown={(e) => key(e, k)}>
      <span class="lead">{#if st !== "idle"}<StatusIcon status={st} />{:else}<Icon name={k === START ? "edit" : "chat"} size={14} />{/if}</span>
      <span class="t">{label(k)}</span>
      <button class="x" type="button" tabindex="-1" aria-label={t("{name} 탭 닫기", { name: label(k) })} title={t("닫기 (⌘W)")} onclick={(e) => closeKey(e, k)}>
        <Icon name="close" size={12} />
      </button>
    </div>
  {/each}
  <button class="plus" type="button" title={t("새로 만들기")} aria-label={t("새 대화")} data-newmenu aria-haspopup="menu"
    aria-expanded={!!ui.newMenu && ui.newMenu.from === plusBtn} bind:this={plusBtn} onclick={(e) => ui.toggleNewMenu(e.currentTarget, "right")}>
    <Icon name="plus" size={15} />
  </button>
  {#if canOpenPanel}
    <button class="panel" type="button" data-open-panel title={t("오른쪽 패널 열기")} aria-label={t("오른쪽 패널 열기")} onclick={() => ui.setPanel(width, true)}>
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
  .tabs::-webkit-scrollbar { display: none; }
  .tab {
    position: relative; display: flex; align-items: center; gap: 7px; height: 30px; max-width: 220px; min-width: 88px; flex: 0 1 auto;
    padding: 0 4px 0 11px; border-radius: var(--r-md); color: var(--text-2);
    font-size: var(--fs-small); white-space: nowrap; cursor: pointer;
    transition: background-color .12s ease, color .12s ease;
  }
  /* 이웃 탭 사이 선. 지금 탭·마우스를 올린 탭의 양옆은 알약 바탕이 경계라 숨긴다 */
  .tab + .tab::before { content: ""; position: absolute; left: -3px; top: 8px; bottom: 8px; width: 1px; background: var(--border-strong); }
  .tab.on::before, .tab.on + .tab::before, .tab:hover::before, .tab:hover + .tab::before { opacity: 0; }
  .where {
    display: inline-flex; align-items: center; gap: 6px; flex: none; max-width: 180px; height: 30px; padding: 0 10px 0 4px; margin-right: 4px;
    color: var(--text-2); font-size: var(--fs-small); font-weight: 600; border-right: 1px solid var(--border-strong);
  }
  .wn { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .tab:hover { background: var(--surface-hover); color: var(--text-1); }
  /* 패널이 열려 자리가 좁아도 지금 탭 이름은 읽히게(이슈 483). 모자라면 탭 줄을 옆으로 민다 */
  .tab.on { min-width: 140px; background: var(--surface-selected); color: var(--text-1); font-weight: 500; }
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
