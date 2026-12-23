<script lang="ts">
  // 공용 창 상자(이슈 427): 덮개·상자 모양·제목, 초점 가두기·Esc·바깥 누르기를 여기 한 곳에서 맡는다.
  // 새 창은 이것으로 감싸고 내용만 둔다. 처음 초점을 줄 버튼에는 data-first 를 붙인다(없으면 창 자체).
  import type { Snippet } from "svelte";
  import { t } from "../i18n/index.svelte";
  import Icon from "./Icon.svelte";
  import { modal } from "./modal";

  let { label, sub, ask = false, describedby, width = 560, height = 82, busy = false, onclose, onesc, children }: {
    /** 창 제목이자 화면 읽기 프로그램이 읽는 이름 */
    label: string;
    /** 제목 아래 작은 글(폴더 이름 등) */
    sub?: string;
    /** 확인 상자: 제목을 보이지 않고 다른 창 위에 뜬다 */
    ask?: boolean;
    /** 열릴 때 이름과 함께 읽어 줄 글의 id(확인 상자의 물음) */
    describedby?: string;
    /** 폭(px)과 가장 큰 높이(창 높이의 %) */
    width?: number;
    height?: number;
    /** 일하는 중이라 닫으면 안 되는 때: ×도 흐리게 */
    busy?: boolean;
    /** 바깥 누르기·Esc. 지금 닫으면 안 되는 때(일하는 중)는 부르는 쪽이 거른다 */
    onclose: () => void;
    /** Esc 를 다르게 쓸 때만(펼친 것부터 접기 등) */
    onesc?: () => void;
    children: Snippet;
  } = $props();

  // 누르기와 떼기가 둘 다 덮개 위일 때만 닫는다(칸에서 글을 끌어 고르다 밖에서 떼도 닫히지 않게)
  let down = false;
</script>

<div class="veil" class:ask role="presentation"
  onmousedown={(e) => {
    down = e.target === e.currentTarget;
    if (down) e.preventDefault(); // 쓰던 칸의 초점을 잃지 않게. '계속 쓰기'를 고르면 그 칸으로 돌아간다
  }}
  onmouseup={(e) => (down = down && e.target === e.currentTarget)}
  onclick={(e) => { if (down && e.target === e.currentTarget) onclose(); }}>
  <div class="box" role={ask ? "alertdialog" : "dialog"} aria-modal="true" aria-label={label} aria-describedby={describedby} tabindex="-1"
    style:width="min({width}px, 92vw)" style:max-height="{height}vh" use:modal={onesc ?? onclose}>
    {#if !ask}
      <div class="head">
        <h2>{label}{#if sub}<small>{sub}</small>{/if}</h2>
        <button class="x" type="button" aria-label={t("창 닫기")} title={t("창 닫기")} disabled={busy} onclick={onclose}><Icon name="close" size={16} /></button>
      </div>
    {/if}
    {@render children()}
  </div>
</div>

<style>
  .veil { position: fixed; inset: 0; z-index: 40; display: grid; place-items: center; background: var(--veil); animation: veil .15s ease-out; }
  .veil.ask { z-index: 55; }
  .box {
    display: flex; flex-direction: column; gap: 10px; overflow-y: auto; padding: 18px 20px; word-break: keep-all;
    background: var(--surface); border-radius: var(--r-lg); box-shadow: var(--shadow-window); animation: rise .15s ease-out;
  }
  .box:focus { outline: none; }
  /* 제목 줄과 마무리 줄은 스크롤해도 붙어 있어, Tab 으로 옮긴 칸이 그 뒤에 가리지 않게 자리를 비워 둔다 */
  .box:not([role="alertdialog"]) { padding-top: 0; scroll-padding-block: 60px 68px; }
  .head { position: sticky; top: 0; z-index: 2; display: flex; align-items: flex-start; gap: 12px; margin: 0 -20px -4px; padding: 18px 20px 4px; background: var(--surface); }
  h2 { flex: 1; min-width: 0; margin: 0; font-size: var(--fs-window); line-height: 1.4; letter-spacing: -.01em; }
  h2 small { display: block; margin-top: 2px; font-size: var(--fs-small); font-weight: 400; letter-spacing: 0; color: var(--text-3); overflow-wrap: anywhere; }
  .x { flex: none; display: grid; place-items: center; width: 28px; height: 28px; margin: -2px -6px 0 0; padding: 0; border: 0; border-radius: var(--r-sm); background: none; color: var(--text-3); cursor: pointer; }
  .x:disabled { opacity: .4; cursor: default; }
  .x:hover:not(:disabled) { background: var(--surface-hover); color: var(--text-1); }
  /* 마무리 버튼 줄(.acts 가 맨 끝에 있으면): 내용이 길어 스크롤해도 창 맨 아래에 붙어 있다 */
  .box:not([role="alertdialog"]):has(> :global(.acts:last-child)), .box:has(> :global(form:last-child > .acts:last-child)) { padding-bottom: 0; }
  .box:not([role="alertdialog"]) > :global(.acts:last-child), .box > :global(form:last-child > .acts:last-child) {
    position: sticky; bottom: 0; z-index: 1; margin: 6px -20px 0; padding: 12px 20px; border-top: 1px solid var(--border); background: var(--surface);
  }
  @keyframes veil { from { opacity: 0; } }
  @keyframes rise { from { opacity: 0; transform: translateY(6px); } }
  @media (prefers-reduced-motion: reduce) { .veil, .box { animation: none; } }
</style>
