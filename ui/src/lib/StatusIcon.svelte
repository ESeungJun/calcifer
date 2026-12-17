<script lang="ts">
  // 대화 상태 아이콘(#96): 진행·확인 기다림(물음표)·고를 것 있음(목록)·새 답(초록 체크)·실패. 시안 2.0 의 ICON 과 같은 모양.
  import type { Status } from "../app";
  import { t, tk } from "../i18n/index.svelte";

  let { status }: { status: Status | "pick" | "none" } = $props();
  const TIP: Record<string, string> = {
    running: tk("요청을 처리하는 중이에요"),
    queued: tk("같은 폴더를 쓰는 다른 대화가 끝나기를 기다려요"),
    waiting: tk("변경을 시작할지 확인해 주세요"),
    pick: tk("고를 것이 있어요. 열어서 골라 주세요"),
    unread: tk("새 답이 왔어요. 열면 사라져요"),
    failed: tk("끝나지 못했어요. 열어서 이유를 봐 주세요"),
    idle: tk("쉬고 있어요. 이어서 요청할 수 있어요"),
  };
</script>

<!-- 상태가 없으면 자리도 차지하지 않는다(이슈 103 작업 중 요청) -->
{#if TIP[status]}
<span class="ico" title={t(TIP[status])} role="img" aria-label={t(TIP[status])}>
  {#if status === "running" || status === "queued"}
    <svg class="spin" class:slow={status === "queued"} viewBox="0 0 16 16" aria-hidden="true">
      <circle cx="8" cy="8" r="6" fill="none" stroke="var(--border-strong)" stroke-width="2" />
      <path d="M8 2a6 6 0 0 1 6 6" fill="none" stroke="var(--accent)" stroke-width="2" stroke-linecap="round" />
    </svg>
  {:else if status === "waiting"}
    <svg viewBox="0 0 16 16" aria-hidden="true">
      <circle cx="8" cy="8" r="7" fill="var(--accent-soft)" stroke="var(--accent)" stroke-width="1.4" />
      <path d="M6.2 6.2a1.9 1.9 0 1 1 2.6 1.8c-.5.2-.8.6-.8 1.1v.4" fill="none" stroke="var(--accent-text)" stroke-width="1.4" stroke-linecap="round" />
      <circle cx="8" cy="11.6" r=".8" fill="var(--accent-text)" />
    </svg>
  {:else if status === "pick"}
    <!-- 보기 목록에서 하나를 고르는 모양: 물음표(변경 확인)와 같은 강조색, 다른 그림 -->
    <svg viewBox="0 0 16 16" aria-hidden="true">
      <circle cx="8" cy="8" r="7" fill="var(--accent-soft)" stroke="var(--accent)" stroke-width="1.4" />
      <circle cx="5.4" cy="6" r="1" fill="var(--accent-text)" />
      <path d="M7.6 6h3.2" stroke="var(--accent-text)" stroke-width="1.4" stroke-linecap="round" />
      <circle cx="5.4" cy="10" r="1" fill="none" stroke="var(--accent-text)" stroke-width=".9" />
      <path d="M7.6 10h3.2" stroke="var(--accent-text)" stroke-width="1.4" stroke-linecap="round" />
    </svg>
  {:else if status === "unread"}
    <svg viewBox="0 0 16 16" aria-hidden="true">
      <circle cx="8" cy="8" r="7" fill="var(--success-soft)" stroke="var(--success)" stroke-width="1.4" />
      <path d="M5 8.2l2 2 4-4.2" fill="none" stroke="var(--success)" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" />
    </svg>
  {:else if status === "idle"}
    <svg viewBox="0 0 16 16" aria-hidden="true">
      <path d="M3.5 3.5h9a1.5 1.5 0 0 1 1.5 1.5v5a1.5 1.5 0 0 1-1.5 1.5H8l-2.8 2.3v-2.3H3.5A1.5 1.5 0 0 1 2 10V5a1.5 1.5 0 0 1 1.5-1.5z" fill="none" stroke="var(--text-3)" stroke-width="1.3" stroke-linejoin="round" />
    </svg>
  {:else if status === "failed"}
    <svg viewBox="0 0 16 16" aria-hidden="true">
      <circle cx="8" cy="8" r="7" fill="none" stroke="var(--danger)" stroke-width="1.4" />
      <path d="M8 4.5v4.2" stroke="var(--danger)" stroke-width="1.6" stroke-linecap="round" />
      <circle cx="8" cy="11.3" r=".9" fill="var(--danger)" />
    </svg>
  {/if}
</span>
{/if}

<style>
  .ico { width: 14px; height: 14px; flex: none; display: inline-grid; place-items: center; }
  svg { width: 14px; height: 14px; }
  @keyframes spin { to { transform: rotate(360deg); } }
  .spin { animation: spin 1s linear infinite; transform-origin: 50% 50%; }
  .spin.slow { animation-duration: 2.4s; }
  @media (prefers-reduced-motion: reduce) { .spin { animation: none; } }
</style>
