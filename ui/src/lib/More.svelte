<script lang="ts">
  // 긴 안내 글: 첫 문장만 보이고 나머지는 '자세히'를 눌러 펼친다(이슈 357, 2026-12-18 결정).
  // 경고와 따라 하는 순서 글에는 쓰지 않는다(누르기 전에 다 읽혀야 한다).
  // 뒤 문장에 '밖으로 보내요·누구나 볼 수 있어요·꼭 확인해 주세요' 같은 알림이 있는 글도 쓰지 않는다.
  import { t } from "../i18n/index.svelte";
  let { text }: { text: string } = $props();
  let open = $state(false);
  // 첫 문장 끝(마침표·물음표 뒤 빈칸이나 줄바꿈)에서 나눈다. 'Node.js'·'.env' 처럼 뒤에 글자가 붙은 점은 건너뛴다
  const cut = $derived.by(() => {
    const m = text.match(/^(.+?[.?!])\s+(\S[\s\S]*)$/);
    return m ? { head: m[1], rest: m[2] } : { head: text, rest: "" };
  });
</script>

{cut.head}{#if cut.rest}{#if open}{" "}{cut.rest}{/if}{" "}<button type="button" class="more" aria-expanded={open} onclick={() => (open = !open)}>{open ? t("접기") : t("자세히")}</button>{/if}

<style>
  .more { border: 0; background: none; padding: 0; font: inherit; color: var(--text-2); text-decoration: underline; text-underline-offset: 2px; cursor: pointer; border-radius: var(--r-sm); white-space: nowrap; }
  .more:hover { color: var(--text); }
</style>
