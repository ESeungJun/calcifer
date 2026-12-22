<script lang="ts">
  import Dialog from "./Dialog.svelte";
  import { t } from "../i18n/index.svelte";
  // 다시 보내기 전 확인(#129). 실패·한도 카드에서 마지막 요청을 다시 보내는데, 그 요청 뒤에 파일을 바꿨을 때 뜬다:
  // 파일을 둘지, 가장 최근 변경을 되돌릴지 묻는다. 되돌리기는 가장 최근 변경 한 번만 되므로,
  // 뒤에 변경이 둘 이상이면 되돌리기를 내지 않는다(말풍선의 다시 보내기는 이슈 299 에서 뺐다).
  let { changes, files, canRevert, onpick }: {
    /** 이 요청 뒤 파일 변경 횟수 */
    changes: number;
    /** 가장 최근 변경에서 바뀐 파일 이름 */
    files: string[];
    canRevert: boolean;
    onpick: (choice: "revert" | "keep" | null) => void;
  } = $props();

  const revertable = $derived(canRevert && changes === 1);
</script>

<Dialog label={t("다시 보내기 전에")} width={460} onclose={() => onpick(null)}>
  {#if changes > 0}
    <p>{changes === 1 ? t("이 요청 뒤에 파일을 바꿨어요. 다시 보내도 파일은 지금 그대로예요.") : t("이 요청 뒤에 파일을 {n}번 바꿨어요. 다시 보내도 파일은 지금 그대로예요.", { n: changes })}</p>
    {#if revertable && files.length}
      <p class="files">{files.length > 5 ? t("가장 최근에 바뀐 파일: {files} 외 {n}개", { files: files.slice(0, 5).join(", "), n: files.length - 5 }) : t("가장 최근에 바뀐 파일: {files}", { files: files.join(", ") })}</p>
    {:else if changes > 1}
      <p>{t("되돌리기는 가장 최근 변경만 돼서, 이 요청 앞 상태로는 돌릴 수 없어요.")}</p>
    {/if}
  {/if}
  <div class="acts">
    <button class="btn" type="button" onclick={() => onpick(null)}>{t("취소")}</button>
    {#if revertable}
      <button class="btn" type="button" onclick={() => onpick("revert")}>{t("파일 되돌리고 보내기")}</button>
    {/if}
    <button class="btn primary" type="button" data-first onclick={() => onpick("keep")}>{changes > 0 ? t("파일은 두고 보내기") : t("보내기")}</button>
  </div>
</Dialog>

<style>
  p { margin: 0; color: var(--text-2); text-wrap: pretty; word-break: keep-all; }
  .files { color: var(--text-1); overflow-wrap: anywhere; }
  .acts { display: flex; justify-content: flex-end; gap: 8px; margin-top: 4px; flex-wrap: wrap; }
</style>
