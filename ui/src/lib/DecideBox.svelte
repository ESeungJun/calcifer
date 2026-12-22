<script lang="ts">
  // 확인 상자(이슈 260): AI 가 허락을 구하거나 고르라고 할 때 쓰는 공통 모양.
  // 무엇을 정하는지 한 줄, 번호 붙은 선택지와 고르면 일어나는 일, 키 안내.
  // 키: 숫자는 입력칸에 글을 쓰는 중이 아니면 어디서나, ↑↓·Enter·Esc 는 상자 안에서.
  // 강조는 언제나 하나다(이슈 323): 마우스를 올려도 키보드로 옮겨도 같은 `sel` 을 옮긴다.
  import { tick, type Snippet } from "svelte";
  import { t } from "../i18n/index.svelte";
  /** write: 고르면 그 칸이 입력 칸으로 바뀌는 선택지('직접 쓰기', 이슈 323). 적은 글은 `onwrite` 로 간다 */
  export type Option = { label: string; desc?: string; primary?: boolean; write?: boolean };

  let {
    title,
    options,
    onpick,
    onwrite,
    onclose,
    label,
    disabled = false,
    active = true,
    cancel = -1,
    start = 0,
    body,
    footer,
  }: {
    title: string;
    options: Option[];
    onpick: (index: number) => void;
    /** write 선택지에 적은 글 */
    /** false 를 돌려주면(보내지 못함) 적은 글을 칸에 남긴다 */
    onwrite?: (text: string) => unknown;
    /** 고르지 않고 닫기(오른쪽 위 ×, Esc). 주면 × 단추가 보인다(이슈 323) */
    onclose?: () => void;
    /** 상자 이름(화면 읽기용). 없으면 "확인해 주세요" */
    label?: string;
    disabled?: boolean;
    /** 숫자 키를 받는 상자인지(마지막 결정에만) */
    active?: boolean;
    /** Esc 로 고를 선택지(없으면 -1) */
    cancel?: number;
    /** 처음 포커스를 둘 선택지. 추천(1번)이 되돌리기 어려운 일까지 허락하면 안전한 쪽에 둔다(이슈 431) */
    start?: number;
    /** 제목과 선택지 사이에 둘 내용(계획 확인의 지울 파일·명령 목록, 이슈 431) */
    body?: Snippet;
    /** 키 안내 줄 오른쪽에 둘 것(계획 확인의 '다르게 해 달라고 하기' 링크) */
    footer?: Snippet;
  } = $props();

  // svelte-ignore state_referenced_locally
  let sel = $state(start);
  let box: HTMLElement | undefined = $state();
  const uid = Math.random().toString(36).slice(2, 8);

  let writing = $state(false);
  let text = $state("");
  let field: HTMLInputElement | undefined = $state();

  function pick(i: number) {
    if (disabled || i < 0 || i >= options.length) return;
    sel = i;
    if (options[i].write) {
      writing = true;
      void tick().then(() => field?.focus({ preventScroll: true }));
      return;
    }
    onpick(i);
  }

  /** 마우스가 움직인 보기로 강조를 옮긴다(올려 둔 채 키보드로 옮긴 뒤에도 다시 따라오게 enter 가 아니라 move).
   *  상자 안에 포커스가 있을 때만 포커스도 옮겨, 입력창에 글을 쓰던 포커스는 뺏지 않는다 */
  function hover(i: number, e: MouseEvent) {
    // 처음 포커스를 안전한 쪽에 둔 상자는 마우스가 스쳐도 옮기지 않는다: 뒤이은 Enter 가 넓은 허락이 된다(이슈 431 보안 리뷰)
    if (start > 0 || disabled || writing || sel === i) return;
    sel = i;
    if (box?.contains(document.activeElement)) (e.currentTarget as HTMLElement).focus({ preventScroll: true });
  }

  function send() {
    const v = text.trim();
    if (!v || disabled) return;
    // 보내지 못했으면(false) 적은 글을 지우지 않는다(이슈 338)
    void Promise.resolve(onwrite?.(v)).then((sent) => {
      if (sent === false) return;
      writing = false;
      text = "";
    });
  }

  function onFieldKey(e: KeyboardEvent) {
    if (e.isComposing) return;
    if (e.key === "Enter") {
      e.preventDefault();
      send();
    } else if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      writing = false;
      void tick().then(() => box?.querySelectorAll<HTMLButtonElement>("button.opt")[sel]?.focus({ preventScroll: true }));
    }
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
    }
  }

  /** Esc 는 상자 안 어디에 포커스가 있어도(아래 링크·더 보기 포함) 같게 움직인다 */
  function onEsc(e: KeyboardEvent) {
    if (disabled || e.isComposing) return;
    if (e.key === "Escape" && cancel >= 0) {
      e.preventDefault();
      e.stopPropagation();
      pick(cancel);
    } else if (e.key === "Escape" && onclose) {
      e.preventDefault();
      e.stopPropagation();
      onclose();
    }
  }

  // 새 결정이 뜨면 처음 선택지(start)에 포커스. 보낸 뒤 비어 있는 입력창에 남은 포커스도 옮기고(#265), 글을 쓰던 칸이면 그대로 둔다
  function idle(el: Element | null): boolean {
    if (!el || el === document.body) return true;
    return (el.tagName === "TEXTAREA" || el.tagName === "INPUT") && (el as HTMLTextAreaElement).value === "";
  }
  $effect(() => {
    const at = start;
    if (active && box && idle(document.activeElement)) {
      box.querySelectorAll<HTMLButtonElement>("button.opt")[at]?.focus({ preventScroll: true });
    }
  });
</script>

<svelte:window onkeydown={onWindowKey} />

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="decide" role="group" onkeydown={onEsc} aria-label={label ?? t("확인해 주세요")} bind:this={box}>
  <div class="head">
    <div class="q">{title}</div>
    {#if onclose}
      <button type="button" class="close" aria-label={t("고르지 않고 닫기")} title={t("고르지 않고 닫기 (Esc)")} onclick={() => onclose?.()}>×</button>
    {/if}
  </div>
  {#if body}{@render body()}{/if}
  <div class="opts" class:rec={options.some((o) => o.primary)}>
    {#each options as o, i}
      {#if o.write && writing}
        <div class="opt on write">
          <span class="n" aria-hidden="true">{i + 1}</span>
          <span class="row">
            <input type="text" bind:this={field} bind:value={text} {disabled} aria-label={o.label} placeholder={o.desc ?? o.label}
              autocomplete="off" onkeydown={onFieldKey} />
            <button type="button" class="send" disabled={disabled || !text.trim()} onclick={send}>{t("보내기")}</button>
          </span>
          <span class="d">{t("Enter 로 보내고, Esc 로 보기로 돌아가요")}</span>
        </div>
      {:else}
        <button type="button" class="opt" class:on={sel === i} class:primary={o.primary} {disabled} aria-label={o.label}
          aria-describedby={o.desc ? `d-${uid}-${i}` : undefined}
          onfocus={() => (sel = i)} onmousemove={(e) => hover(i, e)} onkeydown={onBoxKey} onclick={() => pick(i)}>
          <span class="n" aria-hidden="true">{i + 1}</span>
          <span class="l">{o.label}</span>
          {#if o.desc}<span class="d" id="d-{uid}-{i}">{o.desc}</span>{/if}
        </button>
      {/if}
    {/each}
  </div>
  {#if active || footer}
    <div class="foot">
    {#if active}<div class="keys" aria-hidden="true">{cancel >= 0 ? t("숫자 키나 ↑↓·Enter 로 고를 수 있어요 · Esc 는 '{label}'", { label: options[cancel]?.label ?? "" }) : onclose ? t("숫자 키나 ↑↓·Enter 로 고를 수 있어요 · Esc 로 닫아요") : t("숫자 키나 ↑↓·Enter 로 고를 수 있어요")}</div>{/if}
    {#if footer}{@render footer()}{/if}
    </div>
  {/if}
</div>

<style>
  /* 선택지는 한 틀 안의 줄로(이슈 431 시안 2.1). 고른 줄은 면 색과 번호 칸 반전으로 */
  .decide { display: flex; flex-direction: column; gap: 10px; padding: 14px 16px 12px; border-radius: var(--r-lg); background: var(--surface); box-shadow: var(--shadow-card); word-break: keep-all; }
  .head { display: flex; align-items: flex-start; gap: 8px; }
  .q { flex: 1; min-width: 0; font-weight: 600; color: var(--text-1); text-wrap: pretty; }
  .close { flex: none; width: 24px; height: 24px; margin: -2px -4px 0 0; border: 0; border-radius: var(--r-sm); background: none; color: var(--text-3); font-size: 16px; line-height: 1; cursor: pointer; }
  .close:hover { background: var(--surface-hover); color: var(--text-1); }
  .close:focus-visible { outline: 2px solid var(--focus); outline-offset: 1px; }
  .opts { display: flex; flex-direction: column; border: 1px solid var(--border); border-radius: var(--r-md); overflow: hidden; }
  /* 한 줄: 번호 · 이름 · 풀이(좁으면 풀이가 아래로) */
  .opt {
    display: flex; flex-wrap: wrap; align-items: baseline; column-gap: 10px; row-gap: 0; text-align: left;
    padding: 7px 12px; border: 0; border-top: 1px solid var(--border); border-radius: 0; background: var(--surface); color: var(--text-1);
    font: inherit; cursor: pointer;
  }
  .opts > :first-child { border-top: 0; }
  .opt.on:not(:disabled) { background: var(--surface-hover); }
  .opt.write { cursor: default; }
  .row { display: flex; gap: 6px; min-width: 0; }
  .row input { flex: 1; min-width: 0; height: 30px; padding: 0 8px; border: 1px solid var(--border); border-radius: var(--r-sm); background: var(--bg); color: var(--text-1); font: inherit; }
  .row input:focus-visible { outline: 2px solid var(--focus); outline-offset: 1px; }
  .send { flex: none; height: 30px; padding: 0 12px; border: 0; border-radius: var(--r-sm); background: var(--action); color: var(--text-on-action); font: inherit; font-weight: 600; cursor: pointer; }
  .send:disabled { opacity: .5; cursor: default; }
  /* 틀 안 줄이라 포커스 고리는 안쪽에 그린다 */
  .opt:focus-visible { outline: 2px solid var(--focus); outline-offset: -2px; }
  /* 고른 줄의 키보드 포커스는 왼쪽 막대로(굵은 고리는 틀과 겹친다) */
  .opt.on:focus-visible { outline: none; box-shadow: inset 3px 0 0 var(--focus); }
  .opt:disabled { opacity: .5; cursor: default; }
  .opt.on:disabled { opacity: 1; }
  .n { flex: none; align-self: center; display: grid; place-items: center; width: 20px; height: 20px; border-radius: 6px; box-shadow: inset 0 0 0 1px var(--border-strong); color: var(--text-2); font-size: var(--fs-tiny); font-weight: 600; }
  /* 추천이 있으면 번호 칸 채움은 추천 줄에만 고정, 없으면 고른 줄을 따라간다 */
  .opts:not(.rec) .opt.on:not(:disabled) .n, .opt.primary .n { background: var(--primary); color: var(--text-on-primary); box-shadow: none; }
  .l { font-weight: 600; }
  .d { flex: 1 1 14em; min-width: 0; color: var(--text-3); font-size: var(--fs-small); text-wrap: pretty; }
  .opt.write .row, .opt.write .d { flex: 1 1 100%; padding-left: 30px; }
  .foot { display: flex; flex-wrap: wrap; align-items: baseline; justify-content: space-between; gap: 4px 12px; }
  .keys { color: var(--text-3); font-size: var(--fs-tiny); }
</style>
