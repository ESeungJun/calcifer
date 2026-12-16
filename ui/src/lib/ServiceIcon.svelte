<script lang="ts" module>
  /** 기록의 서비스 이름(내 요청 줄 "Claude Code, 모델, 생각할 시간")에서 아이콘 종류를 고른다 */
  import { svcKind, type ServiceKind } from "../app";
  export function serviceOf(meta: string | undefined | null, fallback: string): ServiceKind {
    const name = (meta?.split(",")[0] ?? "").trim() || fallback;
    return svcKind(name);
  }
</script>

<script lang="ts">
  // AI 답 옆 아바타: 그 차례에 쓴 서비스의 아이콘(#103 작업 중 요청). Calcifer 로고는 쓰지 않는다.
  let { kind, size = 26 }: { kind: ServiceKind; size?: number } = $props();
  const LABEL: Record<ServiceKind, string> = { claude: "Claude", codex: "OpenAI Codex", gemini: "Gemini" };
  const rays = [0, 33, 61, 94, 122, 151, 183, 212, 241, 272, 300, 331];
</script>

<span class="ic {kind}" style="--s:{size}px" role="img" aria-label={LABEL[kind]}>
  {#if kind === "claude"}
    <svg viewBox="0 0 24 24" aria-hidden="true">
      {#each rays as a, i}
        <rect x="11.1" y={i % 3 === 0 ? 2.6 : i % 3 === 1 ? 4.2 : 3.4} width="1.8" height={i % 3 === 0 ? 9.4 : i % 3 === 1 ? 7.8 : 8.6}
          rx="0.9" transform="rotate({a} 12 12)" />
      {/each}
    </svg>
  {:else if kind === "gemini"}
    <!-- 네 갈래 별(오목한 변). 상표 그림이 아닌 단순한 반짝임 모양 -->
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <path d="M12 2.5C12.6 7.6 16.4 11.4 21.5 12 16.4 12.6 12.6 16.4 12 21.5 11.4 16.4 7.6 12.6 2.5 12 7.6 11.4 11.4 7.6 12 2.5Z" />
    </svg>
  {:else}
    <svg viewBox="0 0 24 24" aria-hidden="true">
      {#each [0, 60, 120, 180, 240, 300] as a}
        <rect x="9.2" y="3.2" width="5.6" height="11" rx="2.8" transform="rotate({a} 12 12)" />
      {/each}
    </svg>
  {/if}
</span>

<style>
  .ic { width: var(--s); height: var(--s); flex: none; border-radius: 50%; display: grid; place-items: center; }
  .ic svg { width: 72%; height: 72%; }
  .claude { background: var(--claude-soft); }
  .claude rect { fill: var(--claude); }
  .codex { background: var(--codex-bg); }
  .codex rect { fill: none; stroke: var(--codex-fg); stroke-width: 1.5; }
  .gemini { background: var(--gemini-bg); }
  .gemini path { fill: var(--gemini-fg); }
</style>
