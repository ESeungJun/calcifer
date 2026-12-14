<script lang="ts">
  // 새 대화 시작: 일할 폴더를 고르거나 새로 만든다(F1). 고르면 그 폴더의 대화가 열린다.
  import logo from "../assets/moru.svg";
  import { api, errText } from "../app";
  import { ui } from "./store.svelte";

  let naming = $state(false);
  let name = $state("");
  let busy = $state(false);

  const recent = $derived([...new Map(ui.rows.map((r) => [r.folder, r.folder_name])).entries()].slice(0, 5));

  async function choose() {
    busy = true;
    try {
      const f = await api.pickFolder();
      if (f) await ui.startIn(f);
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      busy = false;
    }
  }

  async function make() {
    const n = name.trim();
    if (!n) return;
    busy = true;
    try {
      const f = await api.makeFolder(n);
      await ui.startIn(f);
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      busy = false;
    }
  }
</script>

<section class="start">
  <img class="logo" src={logo} alt="" />
  <h1>어느 폴더에서 일할까요?</h1>
  <p>폴더를 고르면 AI 가 그 폴더 안에서만 읽고 써요. 파일을 바꾸기 전에는 계획을 먼저 보여 드려요.</p>
  <div class="acts">
    <button class="btn primary" type="button" disabled={busy} onclick={choose}>폴더 고르기</button>
    <button class="btn" type="button" disabled={busy} onclick={() => (naming = !naming)}>새 폴더 만들기</button>
  </div>
  {#if naming}
    <form class="name" onsubmit={(e) => { e.preventDefault(); make(); }}>
      <!-- svelte-ignore a11y_autofocus -->
      <input bind:value={name} placeholder="폴더 이름 (예: 가게 홈페이지)" maxlength="40" autofocus aria-label="새 폴더 이름" />
      <button class="btn primary" type="submit" disabled={busy || !name.trim()}>만들기</button>
      <span class="hint">문서 폴더 안 Moru 폴더에 만들어요.</span>
    </form>
  {/if}
  {#if recent.length}
    <div class="recent">
      <div class="lbl">최근 폴더</div>
      {#each recent as [folder, fname] (folder)}
        <button class="row" type="button" title={folder} onclick={() => ui.startIn(folder)}>
          <b>{fname}</b><span>{folder}</span>
        </button>
      {/each}
    </div>
  {/if}
</section>

<style>
  .start { margin: auto; width: min(520px, 90%); text-align: center; display: flex; flex-direction: column; align-items: center; gap: 12px; padding: 40px 0; }
  .logo { width: 44px; height: 44px; }
  h1 { margin: 4px 0 0; font-size: var(--fs-title); text-wrap: balance; }
  p { margin: 0; color: var(--text-2); text-wrap: pretty; }
  .acts { display: flex; gap: 8px; margin-top: 8px; }
  .btn { font-weight: 500; font-size: var(--fs-body); color: var(--text-1); background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-md); padding: 9px 16px; cursor: pointer; }
  .btn:hover { background: var(--surface-hover); }
  .btn.primary { background: var(--primary); color: var(--text-on-primary); border-color: var(--primary); }
  .btn.primary:hover { background: var(--primary-hover); }
  .btn:disabled { opacity: .55; cursor: default; }
  .name { display: flex; flex-wrap: wrap; gap: 8px; justify-content: center; width: 100%; }
  .name input { flex: 1 1 220px; font: inherit; padding: 8px 12px; border: 1px solid var(--border-strong); border-radius: var(--r-md); background: var(--surface); color: var(--text-1); }
  .hint { width: 100%; font-size: var(--fs-small); color: var(--text-3); }
  .recent { width: 100%; margin-top: 18px; text-align: left; display: flex; flex-direction: column; gap: 2px; }
  .lbl { font-size: var(--fs-small); color: var(--text-3); padding: 0 8px 4px; }
  .row { display: flex; flex-direction: column; gap: 1px; padding: 8px 10px; border-radius: var(--r-md); border: 0; background: none; text-align: left; cursor: pointer; min-width: 0; }
  .row:hover { background: var(--surface-hover); }
  .row span { font-size: var(--fs-tiny); color: var(--text-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
