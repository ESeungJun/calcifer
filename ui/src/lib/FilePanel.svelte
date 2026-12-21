<script lang="ts">
  import Caret from "./Caret.svelte";
  // 오른쪽 파일 패널: 폴더 구조와 마지막 변경의 '새 파일'·'바뀐 파일' 표시(#99). 파일을 누르면 패널 안에서 보인다(#204).
  import { api, type Node } from "../app";
  import { tick as settled } from "svelte";
  import FileView from "./FileView.svelte";
  import Icon from "./Icon.svelte";
  import { fileKind, KIND_ICON } from "./filekind";
  import { findNodes } from "./findfile";
  import { openOutside } from "./openfile";
  import { t } from "../i18n/index.svelte";

  let { id, marks, tick }: { id: string; marks: [string[], string[]]; tick: number } = $props();
  let nodes = $state<Node[]>([]);
  let shut = $state<Record<string, boolean>>({});
  /** 패널 안에서 보고 있는 파일(#204) */
  let viewing = $state<Node | null>(null);
  let tree: HTMLElement | undefined = $state();
  /** 파일 이름 찾기(이슈 160). 찾는 동안은 접은 폴더도 펼쳐 보인다 */
  let query = $state("");
  const shown = $derived(findNodes(nodes, query));

  // 진행 알림(도구를 쓸 때마다)마다 폴더를 다시 훑지 않게 1.5초에 한 번으로 묶는다(이슈 418).
  // 묶는 동안 온 알림은 마지막에 한 번 읽는다. 늦게 온 응답이 새 목록을 덮지 않게 차례 번호를 본다
  const TREE_GAP = 1500;
  let treeAt = 0;
  let treeSeq = 0;
  function loadTree() {
    treeAt = Date.now();
    const seq = ++treeSeq;
    api.tree(id).then((n) => { if (seq === treeSeq) nodes = n; }).catch(() => { if (seq === treeSeq) nodes = []; });
  }
  $effect(() => {
    void tick;
    const wait = TREE_GAP - (Date.now() - treeAt);
    if (wait <= 0) return void loadTree();
    const t = setTimeout(loadTree, wait);
    return () => clearTimeout(t);
  });

  const added = $derived(new Set(marks[0]));
  const modified = $derived(new Set(marks[1]));

  function hidden(n: Node): boolean {
    const parts = n.rel.split("/");
    for (let i = 1; i < parts.length; i++) if (shut[parts.slice(0, i).join("/")]) return true;
    return false;
  }

  function pick(n: Node) {
    if (n.dir) shut[n.rel] = !shut[n.rel];
    else viewing = n;
  }

  /** 목록으로 돌아오면 보던 파일 줄에 포커스를 돌려준다(키보드로 이어 보기) */
  async function back() {
    const rel = viewing?.rel;
    viewing = null;
    await settled();
    [...(tree?.querySelectorAll<HTMLElement>("[data-rel]") ?? [])].find((b) => b.dataset.rel === rel)?.focus();
  }

  /** 앱에서 열기(바깥 앱) */
  function open(n: Node) {
    void openOutside(id, n.rel, n.name);
  }
</script>

<div class="fp">
  {#if viewing}
    <FileView {id} node={viewing} {tick} onback={back} onopen={open} />
  {:else}
  {#if nodes.length}
    <input class="find" type="search" bind:value={query} placeholder={t("파일 이름 찾기")} aria-label={t("파일 이름 찾기")}
      onkeydown={(e) => e.key === "Escape" && (query = "")} />
  {/if}
  <div class="tree" bind:this={tree}>
    {#if !nodes.length}<p class="empty">{t("폴더가 비어 있어요.")}</p>{:else if !shown.length}<p class="empty">{t("'{q}' 이(가) 든 이름이 없어요.", { q: query.trim() })}</p>{/if}
    {#each shown as n (n.rel)}
      {#if query.trim() || !hidden(n)}
        <button class="n" class:d={n.dir} type="button" style="padding-left:{6 + n.depth * 14}px"
          data-rel={n.rel} onclick={() => pick(n)} title={n.rel}>
          <span class="caret">{#if n.dir}<Caret open={!shut[n.rel]} />{/if}</span>
          {#if n.dir}
            <span class="ic dir"><Icon name={shut[n.rel] ? "folder" : "folderOpen"} size={18} /></span>
          {:else}
            <span class="ic k-{fileKind(n.name)}"><Icon name={KIND_ICON[fileKind(n.name)]} size={18} /></span>
          {/if}
          <span class="nm">{n.name}</span>
          {#if added.has(n.rel)}<span class="tag new">{t("새 파일")}</span>{:else if modified.has(n.rel)}<span class="tag mod">{t("바뀐 파일")}</span>{/if}
        </button>
      {/if}
    {/each}
  </div>
  <!-- 범례는 꼬리표 한 줄만 두고 풀이는 마우스를 올리면(이슈 431 진단: 늘 떠 있는 설명 줄이기) -->
  <div class="legend" title={t("마지막 변경에서 생기거나 바뀐 파일이에요. 누르면 여기서 보여요.")}>
    <span class="tag new">{t("새 파일")}</span><span class="tag mod">{t("바뀐 파일")}</span>
  </div>
  {/if}
</div>

<style>
  .fp { flex: 1; display: flex; flex-direction: column; min-height: 0; }
  .tree { flex: 1; overflow-y: auto; display: flex; flex-direction: column; gap: 1px; min-height: 0; }
  .empty { color: var(--text-3); margin: 4px; }
  .find { font: inherit; font-size: var(--fs-small); color: var(--text-1); background: var(--bg); border: 1px solid var(--border); border-radius: var(--r-md); padding: 5px 8px; margin: 0 0 6px; min-width: 0; }
  .n {
    display: flex; align-items: center; gap: 6px; padding: 4px 6px; border-radius: var(--r-sm); color: var(--text-2);
    border: 0; background: none; text-align: left; cursor: pointer; min-width: 0;
  }
  .n:hover { background: var(--surface-hover); }
  .n.d { color: var(--text-1); font-weight: 500; }
  .caret { width: 10px; flex: none; display: inline-grid; place-items: center; color: var(--text-3); font-size: var(--fs-tiny); }
  /* 종류 아이콘(이슈 185): 모양으로 먼저 구분하고, 폴더·표·PDF 만 색으로 한 번 더 */
  .ic { display: inline-flex; flex: none; color: var(--text-3); }
  .ic.dir { color: var(--text-2); }
  .ic.k-sheet { color: var(--success-text); }
  .ic.k-pdf { color: var(--danger-text); }
  .nm { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .tag { font-size: var(--fs-tiny); font-weight: 600; border-radius: var(--r-xs); padding: 1px 6px; flex: none; margin-right: 4px; }
  .tag.new { background: var(--success-soft); color: var(--success-text); }
  .tag.mod { background: var(--surface-hover); color: var(--text-2); }
  .legend { color: var(--text-3); line-height: 1.6; padding: 8px 4px 0; border-top: 1px solid var(--border); }
</style>
