<script lang="ts">
  // 위쪽 대화 탭(#99). 대화 영역과 면 색·아래 선으로 나눈다. 탭마다 상태 아이콘과 닫기.
  import StatusIcon from "./StatusIcon.svelte";
  import { SETTINGS, START, ui } from "./store.svelte";

  function label(key: string): string {
    if (key === SETTINGS) return "설정";
    if (key === START) return "새 대화";
    return ui.row(key)?.title ?? "대화";
  }

  function closeKey(e: KeyboardEvent | MouseEvent, key: string) {
    e.stopPropagation();
    ui.close(key);
  }

  function aux(e: MouseEvent, key: string) {
    if (e.button === 1) closeKey(e, key); // 가운데 버튼으로 닫기
  }
</script>

<div class="tabs" role="tablist" aria-label="열린 대화">
  {#each ui.tabs as key (key)}
    {@const st = key === SETTINGS || key === START ? "idle" : (ui.row(key)?.status ?? "idle")}
    <div class="tab" class:on={ui.active === key} role="tab" tabindex="0" aria-selected={ui.active === key}
      title={label(key)}
      onclick={() => ui.select(key)}
      onauxclick={(e) => aux(e, key)}
      onkeydown={(e) => { if (e.key === "Enter" || e.key === " ") ui.select(key); }}>
      {#if key === SETTINGS}
        <svg class="gear" viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="2.2" fill="none" stroke="currentColor" stroke-width="1.4"/><path d="M8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M3.4 12.6l1.4-1.4M11.2 4.8l1.4-1.4" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/></svg>
      {:else}
        <StatusIcon status={st === "idle" ? "none" : st} />
      {/if}
      <span class="t">{label(key)}</span>
      <button class="x" type="button" aria-label="{label(key)} 탭 닫기" onclick={(e) => closeKey(e, key)}>✕</button>
    </div>
  {/each}
  <button class="tab-plus" type="button" title="새 대화" aria-label="새 대화" onclick={() => ui.newChat()}>＋</button>
</div>

<style>
  .tabs {
    height: 42px; flex: none; display: flex; align-items: flex-end; gap: 2px; padding: 0 8px;
    background: var(--tabbar); border-bottom: 1px solid var(--border); overflow-x: auto; overflow-y: hidden;
    scrollbar-width: none;
  }
  .tab {
    display: flex; align-items: center; gap: 8px; height: 34px; max-width: 220px; min-width: 96px; flex: 0 1 auto;
    padding: 0 6px 0 12px; border-radius: var(--r-md) var(--r-md) 0 0; color: var(--text-2);
    font-size: var(--fs-small); white-space: nowrap; cursor: pointer; border: 1px solid transparent; border-bottom: 0;
  }
  .tab:hover { background: var(--surface-hover); }
  .tab.on { background: var(--bg); color: var(--text-1); border-color: var(--border); margin-bottom: -1px; height: 35px; }
  .t { overflow: hidden; text-overflow: ellipsis; flex: 1; min-width: 0; }
  .gear { width: 14px; height: 14px; flex: none; }
  .x {
    width: 18px; height: 18px; flex: none; border: 0; background: none; color: var(--text-3);
    border-radius: var(--r-xs); display: grid; place-items: center; font-size: var(--fs-tiny); cursor: pointer;
  }
  .x:hover { background: var(--surface-selected); color: var(--text-1); }
  .tab-plus {
    width: 30px; height: 30px; flex: none; margin: 0 0 3px 4px; display: grid; place-items: center;
    color: var(--text-2); border-radius: var(--r-md); font-size: var(--fs-window); border: 0; background: none; cursor: pointer;
  }
  .tab-plus:hover { background: var(--surface-hover); }
</style>
