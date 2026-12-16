<script lang="ts">
  // 진행 중 친구(이슈 160 '캐릭터'): 일하는 동안 작은 불씨가 움직여 지금 상태를 친근하게 보여 준다.
  // 특정 작품의 캐릭터를 본뜨지 않은 단순한 모양이다. 설정 › 화면에서 끌 수 있고, 움직임 줄이기를 켠 컴퓨터에서는 움직이지 않는다.
  import type { Status } from "../app";
  import { t, tk } from "../i18n/index.svelte";

  let { status }: { status: Status } = $props();
  const TIP: Partial<Record<Status, string>> = {
    running: tk("열심히 일하는 중이에요"),
    queued: tk("차례를 기다리며 쉬는 중이에요"),
    waiting: tk("확인해 주시길 기다려요"),
  };
</script>

{#if TIP[status]}
  <span class="buddy {status}" title={t(TIP[status]!)} role="img" aria-label={t(TIP[status]!)}>
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <path class="body" d="M12 2.5c1.2 3 4.8 4.6 4.8 9.4a4.8 4.8 0 0 1-9.6 0c0-2.4 1.1-3.6 2-4.6.2 1.3.8 2.1 1.6 2.4-.3-2.8.4-5.2 1.2-7.2z" />
      {#if status === "queued"}
        <path class="eye" d="M9.6 14.2h1.6M12.8 14.2h1.6" />
      {:else}
        <circle class="dot" cx="10.4" cy="14" r=".9" />
        <circle class="dot" cx="13.6" cy="14" r=".9" />
      {/if}
      {#if status === "waiting"}<text x="17.5" y="7" class="q">?</text>{/if}
    </svg>
  </span>
{/if}

<style>
  .buddy { display: inline-flex; width: 20px; height: 20px; flex: none; }
  svg { width: 100%; height: 100%; overflow: visible; }
  .body { fill: var(--accent); transform-origin: 12px 20px; }
  .dot { fill: var(--surface); }
  .eye { stroke: var(--surface); stroke-width: 1.2; stroke-linecap: round; }
  .q { fill: var(--text-2); font-size: 7px; font-weight: 700; }
  .running .body { animation: flicker 1.1s ease-in-out infinite; }
  .waiting .body { animation: tilt 2.4s ease-in-out infinite; }
  .queued .body { opacity: .7; }
  @keyframes flicker { 0%, 100% { transform: scale(1, 1); } 50% { transform: scale(.94, 1.08); } }
  @keyframes tilt { 0%, 100% { transform: rotate(0); } 50% { transform: rotate(-8deg); } }
  @media (prefers-reduced-motion: reduce) { .body { animation: none !important; } }
</style>
