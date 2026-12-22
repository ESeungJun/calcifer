<script lang="ts">
  // 대화 안 사진 미리보기. Rust 가 그 대화 폴더·첨부 보관 폴더 안의 사진만 data: 주소로 준다.
  import { api, type FileRef } from "../app";
  import { modal } from "./modal";
  import { openOutside } from "./openfile";
  import { t } from "../i18n/index.svelte";

  // describedby: 썸네일 아래 상태 글(읽음 등)의 id. 화면 읽기 프로그램이 파일 이름과 함께 읽게 한다(이슈 139)
  let { id, file, size = 120, describedby }: { id: string; file: FileRef; size?: number; describedby?: string } = $props();
  let src = $state<string | null>(null);
  let big = $state(false);

  $effect(() => {
    src = null;
    if (file.image) api.image(id, file.path).then((s) => (src = s)).catch(() => (src = null));
  });

  function open() {
    if (file.image && src) big = true;
    else void openOutside(id, file.path, file.name);
  }
</script>

<button class="thumb" type="button" onclick={open} title={file.name} style="--size:{size}px" aria-describedby={describedby}>
  {#if src}
    <img {src} alt={file.name} />
  {:else}
    <span class="name">{file.name}</span>
  {/if}
</button>

{#if big && src}
  <!-- 키보드 닫기(Esc)는 modal 이 맡는다 -->
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div class="zoom" role="dialog" aria-modal="true" aria-label={t("{name} 크게 보기", { name: file.name })} tabindex="-1"
    onclick={() => (big = false)} use:modal={() => (big = false)}>
    <img {src} alt={file.name} />
  </div>
{/if}

<style>
  .thumb {
    width: var(--size); height: var(--size); padding: 0; border: 1px solid var(--border); border-radius: var(--r-md);
    background: var(--surface-hover); overflow: hidden; cursor: zoom-in; display: grid; place-items: center;
  }
  .thumb img { width: 100%; height: 100%; object-fit: cover; }
  .name { font-size: var(--fs-tiny); color: var(--text-2); padding: 6px; overflow-wrap: anywhere; }
  .zoom {
    position: fixed; inset: 0; z-index: 50; display: grid; place-items: center; cursor: zoom-out;
    background: color-mix(in srgb, var(--text-1) 70%, transparent);
  }
  .zoom:focus { outline: none; }
  .zoom img { max-width: 92vw; max-height: 92vh; border-radius: var(--r-md); }
</style>
