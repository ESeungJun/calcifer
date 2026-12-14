<script lang="ts">
  // 이 폴더 지침(이슈 137): 지침·항상 지킬 것·늘 참고할 파일·기억 범위. 저장 전에 AI 에게 전할 글을 미리 보여 준다.
  // 값은 앱 데이터 폴더(folders.json)에 두고, 이 폴더에서 보내는 새 요청부터 모든 단계 앞에 붙는다.
  import { api, errText, type Candidate, type FolderGuide } from "../app";
  import { ui } from "./store.svelte";

  let { id, onclose }: { id: string; onclose: () => void } = $props();

  let name = $state("");
  let guide = $state("");
  let keep = $state("");
  let refs = $state<string[]>([]);
  let own = $state(false);
  let loaded = $state(false);
  let busy = $state(false);
  let picking = $state(false);
  let files = $state<Candidate[] | null>(null);
  let filter = $state("");

  $effect(() => {
    api.folderGuide(id)
      .then((v) => {
        name = v.folder_name;
        guide = v.guide.guide;
        keep = v.guide.keep.join("\n");
        refs = v.guide.refs;
        own = v.guide.own_memory;
        loaded = true;
      })
      .catch((e) => {
        ui.say(errText(e), true);
        onclose();
      });
  });

  const keepLines = $derived(keep.split("\n").map((l) => l.trim().replace(/^[-*•]\s*/, "")).filter(Boolean));

  /** 엔진 folders::prompt 와 같은 꼴의 미리 보기(저장할 때 엔진이 다시 다듬는다) */
  const preview = $derived.by(() => {
    if (!guide.trim() && !keepLines.length && !refs.length) return "";
    const out = ["사용자가 이 폴더에 정해 둔 지침이에요. 지금 요청과 부딪히면 지금 요청을 따르세요."];
    if (guide.trim()) out.push(guide.trim());
    if (keepLines.length) out.push("항상 지킬 것:", ...keepLines.map((k) => `- ${k}`));
    if (refs.length) out.push(`늘 참고할 파일(일과 관련 있으면 먼저 읽으세요): ${refs.join(", ")}`);
    return out.join("\n");
  });

  async function openPicker() {
    picking = true;
    if (files) return;
    try {
      files = (await api.shareList(id)).files.filter((f) => !f.secret);
    } catch (e) {
      ui.say(errText(e), true);
      picking = false;
    }
  }

  const shown = $derived(
    (files ?? []).filter((f) => !refs.includes(f.rel) && f.rel.toLowerCase().includes(filter.trim().toLowerCase())).slice(0, 200),
  );

  async function save() {
    busy = true;
    const next: FolderGuide = { guide, keep: keepLines, refs, own_memory: own };
    try {
      await api.setFolderGuide(id, next);
      ui.say(preview ? `'${name}' 폴더 지침을 저장했어요. 새 요청부터 써요.` : `'${name}' 폴더 지침을 비웠어요.`);
      onclose();
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      busy = false;
    }
  }
</script>

<div class="veil" role="presentation" onclick={onclose}>
  <div class="box" role="dialog" aria-modal="true" aria-label="폴더 지침" tabindex="-1"
    onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.key === "Escape" && (picking ? (picking = false) : onclose())}>
    <h2>'{name || "이"}' 폴더 지침</h2>
    <p>이 폴더에서 보내는 요청마다 AI 에게 먼저 전해요. 이 컴퓨터에만 저장하고, 새 요청부터 써요.</p>
    {#if !loaded}
      <p>불러오는 중이에요.</p>
    {:else}
      <div class="body">
        <label class="field">
          <b>이 폴더 지침</b>
          <span class="sub">이 폴더에서 하는 일과 원하는 방식을 자유롭게 적어 주세요.</span>
          <textarea rows="4" maxlength="2000" bind:value={guide} placeholder="예: 동네 카페 홍보 자료를 만드는 폴더예요. 손님에게 보내는 글은 존댓말로 써 주세요."></textarea>
        </label>
        <label class="field">
          <b>항상 지킬 것</b>
          <span class="sub">한 줄에 하나씩, 10줄까지 적어요.</span>
          <textarea rows="3" bind:value={keep} placeholder={"예: 가격은 원 단위로\n예: 이모지는 쓰지 않기"}></textarea>
        </label>
        <div class="field">
          <b>늘 참고할 파일</b>
          <span class="sub">일과 관련 있으면 AI 가 먼저 읽어요. 비밀값이 보이는 파일은 고를 수 없어요.</span>
          {#if refs.length}
            <ul class="refs">
              {#each refs as r (r)}
                <li><code>{r}</code><button class="link" type="button" aria-label={`${r} 빼기`} onclick={() => (refs = refs.filter((x) => x !== r))}>빼기</button></li>
              {/each}
            </ul>
          {/if}
          {#if picking}
            <div class="picker">
              <input type="search" placeholder="파일 이름으로 찾기" bind:value={filter} aria-label="파일 이름으로 찾기" />
              {#if !files}
                <p>폴더를 살펴보는 중이에요.</p>
              {:else if !shown.length}
                <p>고를 파일이 없어요.</p>
              {:else}
                <div class="list">
                  {#each shown as f (f.rel)}
                    <button type="button" class="pick" disabled={refs.length >= 10} onclick={() => (refs = [...refs, f.rel])}><code>{f.rel}</code></button>
                  {/each}
                </div>
              {/if}
              <button class="link" type="button" onclick={() => (picking = false)}>다 골랐어요</button>
            </div>
          {:else if refs.length < 10}
            <button class="btn small" type="button" onclick={openPicker}>＋ 파일 고르기</button>
          {/if}
        </div>
        <fieldset class="field">
          <legend><b>기억 범위</b></legend>
          <label class="opt"><input type="radio" name="scope" checked={!own} onchange={() => (own = false)} /> 모든 폴더 기억 함께 쓰기<span class="sub">설정 › 기억의 취향을 이 폴더에도 써요.</span></label>
          <label class="opt"><input type="radio" name="scope" checked={own} onchange={() => (own = true)} /> 이 폴더 기억만 따로<span class="sub">이 폴더에서 배운 취향은 이 폴더에서만 쓰고, 다른 폴더 기억은 붙이지 않아요.</span></label>
        </fieldset>
        <details class="preview">
          <summary>AI 에게 이렇게 전해요</summary>
          {#if preview}<pre>{preview}</pre>{:else}<p>적은 것이 없어서 아무것도 붙이지 않아요.</p>{/if}
        </details>
      </div>
      <div class="acts">
        <button class="btn" type="button" onclick={onclose}>그만두기</button>
        <button class="btn primary" type="button" disabled={busy} onclick={save}>저장</button>
      </div>
    {/if}
  </div>
</div>

<style>
  .veil { position: fixed; inset: 0; z-index: 40; display: grid; place-items: center; background: color-mix(in srgb, var(--text-1) 35%, transparent); }
  .box { width: min(620px, 92vw); max-height: 86vh; display: flex; flex-direction: column; gap: 10px; background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-lg); padding: 18px 20px; }
  h2 { margin: 0; font-size: var(--fs-section); overflow-wrap: anywhere; }
  p { margin: 0; color: var(--text-2); text-wrap: pretty; word-break: keep-all; }
  .body { overflow-y: auto; display: flex; flex-direction: column; gap: 16px; padding-right: 4px; }
  .field { display: flex; flex-direction: column; gap: 4px; border: 0; padding: 0; margin: 0; min-width: 0; }
  .field b { font-weight: 600; }
  .sub { color: var(--text-3); font-size: var(--fs-small); word-break: keep-all; }
  textarea, input[type="search"] {
    font: inherit; color: var(--text-1); background: var(--bg); border: 1px solid var(--border); border-radius: var(--r-md);
    padding: 8px 10px; resize: vertical; margin-top: 2px;
  }
  textarea:focus-visible, input:focus-visible { outline: 2px solid var(--focus); outline-offset: 1px; }
  .refs { list-style: none; margin: 4px 0 0; padding: 0; display: flex; flex-direction: column; gap: 4px; }
  .refs li { display: flex; gap: 10px; align-items: baseline; }
  code { font: var(--fs-small)/1.4 "SF Mono", Menlo, monospace; overflow-wrap: anywhere; min-width: 0; }
  .refs code { flex: 1; }
  .picker { display: flex; flex-direction: column; gap: 6px; border: 1px solid var(--border); border-radius: var(--r-md); padding: 8px 10px; margin-top: 4px; }
  .list { max-height: 180px; overflow-y: auto; display: flex; flex-direction: column; }
  .pick { text-align: left; background: none; border: 0; padding: 4px 6px; border-radius: var(--r-xs); cursor: pointer; color: var(--text-1); }
  .pick:hover:not(:disabled) { background: var(--surface-hover); }
  .opt input { accent-color: var(--accent); }
  .opt { display: flex; flex-wrap: wrap; align-items: baseline; gap: 6px; cursor: pointer; padding: 3px 0; }
  .opt .sub { flex-basis: 100%; padding-left: 22px; }
  .preview summary { cursor: pointer; color: var(--text-2); font-size: var(--fs-small); }
  .preview pre { white-space: pre-wrap; word-break: keep-all; overflow-wrap: anywhere; font: var(--fs-small)/1.5 inherit; background: var(--bg); border: 1px solid var(--border); border-radius: var(--r-md); padding: 8px 10px; margin: 6px 0 0; color: var(--text-2); }
  .link { background: none; border: 0; padding: 0; color: var(--accent-text); cursor: pointer; font-size: var(--fs-small); align-self: flex-start; }
  .acts { display: flex; justify-content: flex-end; gap: 8px; margin-top: 4px; }
  .btn { font-weight: 500; font-size: var(--fs-small); color: var(--text-1); background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-md); padding: 8px 12px; cursor: pointer; }
  .btn.small { align-self: flex-start; padding: 5px 10px; margin-top: 4px; }
  .btn.primary { background: var(--primary); color: var(--text-on-primary); border-color: var(--primary); }
  .btn:disabled { opacity: .5; cursor: default; }
</style>
