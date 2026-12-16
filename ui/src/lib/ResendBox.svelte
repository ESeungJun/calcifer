<script lang="ts">
  import { t } from "../i18n/index.svelte";
  // 다시 보내기 전 확인(#129). 두 경우에 뜬다.
  // 1) 더 앞 요청을 다시 보낼 때: 그 뒤 대화가 숨겨진다는 것을 알린다.
  // 2) 이 요청 뒤에 파일을 바꿨을 때: 파일을 둘지, 가장 최근 변경을 되돌릴지 묻는다.
  //    되돌리기는 가장 최근 변경 한 번만 되므로, 뒤에 변경이 둘 이상이면 되돌리기를 내지 않는다.
  let { hides, changes, files, canRevert, onpick }: {
    /** 이 요청 뒤에 다른 요청이 있어 숨겨지는지 */
    hides: boolean;
    /** 이 요청 뒤 파일 변경 횟수 */
    changes: number;
    /** 가장 최근 변경에서 바뀐 파일 이름 */
    files: string[];
    canRevert: boolean;
    onpick: (choice: "revert" | "keep" | null) => void;
  } = $props();

  const revertable = $derived(canRevert && changes === 1);
  let first = $state<HTMLButtonElement>();
  $effect(() => first?.focus());
</script>

<div class="veil" role="presentation" onclick={() => onpick(null)}>
  <div class="box" role="dialog" aria-modal="true" aria-label={t("다시 보내기 전에")} tabindex="-1"
    onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.key === "Escape" && onpick(null)}>
    <h2>{t("다시 보내기 전에")}</h2>
    {#if hides}
      <p>{t("이 요청 뒤의 대화는 숨겨져요. 요청 아래 ‹ › 로 다시 볼 수 있어요.")}</p>
    {/if}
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
      <button class="btn primary" type="button" bind:this={first} onclick={() => onpick("keep")}>{changes > 0 ? t("파일은 두고 보내기") : t("보내기")}</button>
    </div>
  </div>
</div>

<style>
  .veil { position: fixed; inset: 0; z-index: 40; display: grid; place-items: center; background: color-mix(in srgb, var(--text-1) 35%, transparent); }
  .box { width: min(460px, 92vw); display: flex; flex-direction: column; gap: 10px; background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-lg); padding: 18px 20px; }
  h2 { margin: 0; font-size: var(--fs-section); }
  p { margin: 0; color: var(--text-2); text-wrap: pretty; word-break: keep-all; }
  .files { color: var(--text-1); overflow-wrap: anywhere; }
  .acts { display: flex; justify-content: flex-end; gap: 8px; margin-top: 4px; flex-wrap: wrap; }
  .btn { font-weight: 500; font-size: var(--fs-small); color: var(--text-1); background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-md); padding: 8px 12px; cursor: pointer; }
  .btn:hover { background: var(--surface-hover); }
  .btn.primary { background: var(--primary); color: var(--text-on-primary); border-color: var(--primary); }
</style>
