<script lang="ts">
  // 예시 요청(이슈 172·483): 새 대화와 빈 대화에서 입력창 아래에 보인다. 누르면 입력창에 들어가고 보내지는 않는다
  import { t, tk } from "../i18n/index.svelte";
  import Icon from "./Icon.svelte";

  let { onpick }: { onpick: (text: string) => void } = $props();
  const uid = $props.id();

  // 빈 폴더에서도 말이 되는 것만(사용자 리뷰)
  const EXAMPLES = [
    { icon: "fileWeb", kind: tk("만들기"), text: tk("가게 소개 페이지를 만들어 줘. 영업시간과 대표 메뉴를 넣어 줘") },
    { icon: "fileText", kind: tk("다듬기"), text: tk("아래 글을 읽기 쉬운 말로 다듬어 줘:\n") },
    { icon: "chat", kind: tk("묻기"), text: tk("폴더를 살펴보고 무엇을 할 수 있는지 알려 줘") },
  ] as const;
</script>

<div class="examples" role="group" aria-label={t("예시 요청")}>
  <p id="{uid}-hint" hidden>{t("예시를 누르면 입력창에 들어가요. 수정해서 보내도, 그대로 보내도 돼요.")}</p>
  {#each EXAMPLES as ex (ex.kind)}
    <button type="button" aria-describedby="{uid}-hint" onclick={() => onpick(t(ex.text))}>
      <Icon name={ex.icon} size={17} /><span>{t(ex.text).trim()}</span><small>{t(ex.kind)}</small>
    </button>
  {/each}
</div>

<style>
  .examples { overflow: hidden; border-radius: var(--r-lg); background: var(--surface); box-shadow: var(--shadow-card); }
  button {
    display: flex; align-items: center; gap: 12px; width: 100%; min-height: 44px; padding: 9px 14px; border: 0; background: none;
    color: var(--text-1); font: inherit; text-align: left; word-break: keep-all; cursor: pointer;
  }
  button + button { border-top: 1px solid var(--border); }
  button:hover { background: var(--surface-hover); }
  button:focus-visible { outline: 2px solid var(--focus); outline-offset: -2px; }
  button :global(svg) { flex: none; color: var(--text-3); }
  span { flex: 1; min-width: 0; text-wrap: pretty; }
  small { flex: none; color: var(--text-3); font-size: var(--fs-small); }
</style>
