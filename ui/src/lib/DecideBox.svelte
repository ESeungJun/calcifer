<script lang="ts">
  // 확인 상자(이슈 260): AI 가 허락을 구하거나 고르라고 할 때 쓰는 공통 모양.
  // 무엇을 정하는지 한 줄, 번호 붙은 선택지와 고르면 일어나는 일, 키 안내.
  // 키: 숫자는 입력칸에 글을 쓰는 중이 아니면 어디서나, ↑↓·Enter·Esc 는 상자 안에서.
  import { t } from "../i18n/index.svelte";
  export type Option = { label: string; desc?: string; primary?: boolean };

  let {
    title,
    options,
    onpick,
    label,
    disabled = false,
    active = true,
    cancel = -1,
  }: {
    title: string;
    options: Option[];
    onpick: (index: number) => void;
    /** 상자 이름(화면 읽기용). 없으면 "확인해 주세요" */
    label?: string;
    disabled?: boolean;
    /** 숫자 키를 받는 상자인지(마지막 결정에만) */
    active?: boolean;
    /** Esc 로 고를 선택지(없으면 -1) */
    cancel?: number;
  } = $props();

  let sel = $state(0);
  let box: HTMLElement | undefined = $state();
  const uid = Math.random().toString(36).slice(2, 8);

  function pick(i: number) {
    if (disabled || i < 0 || i >= options.length) return;
    sel = i;
    onpick(i);
  }

  function editing(t: EventTarget | null): boolean {
    const el = t as HTMLElement | null;
    return !!el && (el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.tagName === "SELECT" || el.isContentEditable);
  }

  function onWindowKey(e: KeyboardEvent) {
    if (!active || disabled || e.isComposing || e.metaKey || e.ctrlKey || e.altKey || editing(e.target)) return;
    if (document.querySelector("[role=dialog], [role=alertdialog]")) return; // 다른 창이 떠 있으면 건드리지 않는다
    const n = Number(e.key);
    if (Number.isInteger(n) && n >= 1 && n <= options.length && e.key.length === 1) {
      e.preventDefault();
      pick(n - 1);
    }
  }

  function onBoxKey(e: KeyboardEvent) {
    if (disabled || e.isComposing) return;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      sel = (sel + (e.key === "ArrowDown" ? 1 : -1) + options.length) % options.length;
      box?.querySelectorAll<HTMLButtonElement>("button.opt")[sel]?.focus();
    } else if (e.key === "Escape" && cancel >= 0) {
      e.preventDefault();
      e.stopPropagation();
      pick(cancel);
    }
  }

  // 새 결정이 뜨면 첫 선택지에 포커스. 보낸 뒤 비어 있는 입력창에 남은 포커스도 옮기고(#265), 글을 쓰던 칸이면 그대로 둔다
  function idle(el: Element | null): boolean {
    if (!el || el === document.body) return true;
    return (el.tagName === "TEXTAREA" || el.tagName === "INPUT") && (el as HTMLTextAreaElement).value === "";
  }
  $effect(() => {
    if (active && box && idle(document.activeElement)) {
      box.querySelector<HTMLButtonElement>("button.opt")?.focus({ preventScroll: true });
    }
  });
</script>

<svelte:window onkeydown={onWindowKey} />

<div class="decide" role="group" aria-label={label ?? t("확인해 주세요")} bind:this={box}>
  <div class="q">{title}</div>
  <div class="opts">
    {#each options as o, i}
      <button type="button" class="opt" class:on={sel === i} class:primary={o.primary} {disabled} aria-label={o.label}
        aria-describedby={o.desc ? `d-${uid}-${i}` : undefined}
        onfocus={() => (sel = i)} onkeydown={onBoxKey} onclick={() => pick(i)}>
        <span class="n" aria-hidden="true">{i + 1}</span>
        <span class="l">{o.label}</span>
        {#if o.desc}<span class="d" id="d-{uid}-{i}">{o.desc}</span>{/if}
      </button>
    {/each}
  </div>
  {#if active}
    <div class="keys" aria-hidden="true">{cancel >= 0 ? t("숫자 키나 ↑↓·Enter 로 고를 수 있어요 · Esc 는 '{label}'", { label: options[cancel]?.label ?? "" }) : t("숫자 키나 ↑↓·Enter 로 고를 수 있어요")}</div>
  {/if}
</div>

<style>
  .decide { display: flex; flex-direction: column; gap: 8px; padding: 12px; border: 1px solid var(--accent); border-radius: var(--r-lg); background: var(--surface); word-break: keep-all; }
  .q { font-weight: 600; color: var(--text-1); text-wrap: pretty; }
  .opts { display: flex; flex-direction: column; gap: 4px; }
  .opt {
    display: grid; grid-template-columns: 22px 1fr; column-gap: 8px; align-items: baseline; text-align: left;
    padding: 7px 10px; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg); color: var(--text-1);
    font: inherit; cursor: pointer;
  }
  .opt:hover:not(:disabled), .opt.on { border-color: var(--accent); background: var(--surface-hover); }
  .opt:focus-visible { outline: 2px solid var(--focus); outline-offset: 1px; }
  .opt:disabled { opacity: .5; cursor: default; }
  .opt.primary .l { color: var(--accent-text); }
  .n { grid-row: span 2; display: grid; place-items: center; width: 20px; height: 20px; border-radius: var(--r-sm); background: var(--surface-selected); color: var(--text-2); font-size: var(--fs-small); }
  .l { font-weight: 500; }
  .d { grid-column: 2; color: var(--text-2); font-size: var(--fs-small); text-wrap: pretty; }
  .keys { color: var(--text-3); font-size: var(--fs-small); }
</style>
