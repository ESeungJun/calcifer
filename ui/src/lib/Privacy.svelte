<script lang="ts">
  // 개인정보 고지(이슈 431·483): 아직 아무것도 보내지 않은 대화에서 맨 아래에 한 번만 보인다
  import { t } from "../i18n/index.svelte";

  /** 기록 남기지 않는 대화면 '저장돼요'라고 말하지 않는다 */
  let { secret = false }: { secret?: boolean } = $props();
</script>

<p class="privacy">{t("보낸 내용과 첨부 파일은 고른 AI 서비스로 전달돼요.")}{#if !secret}{" "}{t("대화 기록은 이 기기에만 저장돼요.")}{/if}</p>

<style>
  .privacy { margin: 0; padding: 10px 12px; text-align: center; color: var(--text-3); font-size: var(--fs-tiny); word-break: keep-all; text-wrap: balance; }
</style>
