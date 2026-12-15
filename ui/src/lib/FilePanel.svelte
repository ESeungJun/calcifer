<script lang="ts">
  // 오른쪽 파일 패널: 폴더 구조와 마지막 변경의 '새 파일'·'바뀐 파일' 표시(#99). 두 번 누르면 열린다.
  import { api, errText, type Node } from "../app";
  import { ui } from "./store.svelte";
  import Icon from "./Icon.svelte";
  import { fileKind, KIND_ICON } from "./filekind";

  let { id, marks, tick }: { id: string; marks: [string[], string[]]; tick: number } = $props();
  let nodes = $state<Node[]>([]);
  let shut = $state<Record<string, boolean>>({});

  $effect(() => {
    void tick;
    api.tree(id).then((n) => (nodes = n)).catch(() => (nodes = []));
  });

  const added = $derived(new Set(marks[0]));
  const modified = $derived(new Set(marks[1]));

  function hidden(n: Node): boolean {
    const parts = n.rel.split("/");
    for (let i = 1; i < parts.length; i++) if (shut[parts.slice(0, i).join("/")]) return true;
    return false;
  }

  async function open(n: Node) {
    if (n.dir) {
      shut[n.rel] = !shut[n.rel];
      return;
    }
    try {
      await api.openFile(id, n.rel);
    } catch (e) {
      if (errText(e) === "runnable") {
        // 실행되는 파일은 열기 전에 묻는다(1.x RUNNABLE)
        if (await ui.ask(`'${n.name}' 는 실행되는 파일이에요. 열면 이 컴퓨터에서 실행돼요. 열까요?`, "열기", "그만두기")) {
          api.openFile(id, n.rel, true).catch((err) => ui.say(errText(err), true));
        }
      } else ui.say(errText(e), true);
    }
  }
</script>

<div class="fp">
  <div class="tree">
    {#if !nodes.length}<p class="empty">폴더가 비어 있어요.</p>{/if}
    {#each nodes as n (n.rel)}
      {#if !hidden(n)}
        <button class="n" class:d={n.dir} type="button" style="padding-left:{6 + n.depth * 14}px"
          ondblclick={() => open(n)} onkeydown={(e) => e.key === "Enter" && open(n)} onclick={() => n.dir && open(n)} title={n.rel}>
          <span class="caret">{n.dir ? (shut[n.rel] ? "▸" : "▾") : ""}</span>
          {#if n.dir}
            <span class="ic dir"><Icon name={shut[n.rel] ? "folder" : "folderOpen"} size={18} /></span>
          {:else}
            <span class="ic k-{fileKind(n.name)}"><Icon name={KIND_ICON[fileKind(n.name)]} size={18} /></span>
          {/if}
          <span class="nm">{n.name}</span>
          {#if added.has(n.rel)}<span class="tag new">새 파일</span>{:else if modified.has(n.rel)}<span class="tag mod">바뀐 파일</span>{/if}
        </button>
      {/if}
    {/each}
  </div>
  <div class="legend">
    <span class="tag new">새 파일</span><span class="tag mod">바뀐 파일</span>
    <p>마지막 변경에서 생기거나 바뀐 파일이에요. 두 번 누르면 열려요.</p>
  </div>
</div>

<style>
  .fp { flex: 1; display: flex; flex-direction: column; min-height: 0; }
  .tree { flex: 1; overflow-y: auto; display: flex; flex-direction: column; gap: 1px; min-height: 0; }
  .empty { color: var(--text-3); margin: 4px; }
  .n {
    display: flex; align-items: center; gap: 6px; padding: 4px 6px; border-radius: var(--r-sm); color: var(--text-2);
    border: 0; background: none; text-align: left; cursor: default; min-width: 0;
  }
  .n:hover { background: var(--surface-hover); }
  .n.d { color: var(--text-1); font-weight: 500; cursor: pointer; }
  .caret { width: 10px; flex: none; color: var(--text-3); font-size: var(--fs-tiny); }
  /* 종류 아이콘(이슈 185): 모양으로 먼저 구분하고, 폴더·표·PDF 만 색으로 한 번 더 */
  .ic { display: inline-flex; flex: none; color: var(--text-3); }
  .ic.dir { color: var(--accent-text); }
  .ic.k-sheet { color: var(--success-text); }
  .ic.k-pdf { color: var(--danger-text); }
  .nm { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .tag { font-size: var(--fs-tiny); font-weight: 600; border-radius: var(--r-xs); padding: 1px 6px; flex: none; margin-right: 4px; }
  .tag.new { background: var(--accent-soft); color: var(--accent-text); }
  .tag.mod { background: var(--surface-hover); color: var(--text-2); }
  .legend { color: var(--text-3); line-height: 1.6; padding: 8px 4px 0; border-top: 1px solid var(--border); }
  .legend p { margin: 4px 0 0; text-wrap: pretty; }
</style>
