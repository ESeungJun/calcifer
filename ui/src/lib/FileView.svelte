<script lang="ts">
  // 오른쪽 패널 안 파일 보기(이슈 204). 글·마크다운·표·사진·오피스 글은 여기서, 웹페이지·PDF 는 미리보기 창으로 연다.
  // 자료는 Rust files::peek 이 대화 폴더 안 파일의 앞부분만 읽어 준다(숨김·비밀 이름은 읽지 않음).
  import { api, errText, type Node, type Peek } from "../app";
  import Markdown from "../Markdown.svelte";
  import Icon from "./Icon.svelte";
  import { ui } from "./store.svelte";
  import { t } from "../i18n/index.svelte";

  let { id, node, tick, onback, onopen }: { id: string; node: Node; tick: number; onback: () => void; onopen: (n: Node) => void } = $props();
  /** 미리보기 창을 이미 연 파일(대화가 바뀌어 다시 읽을 때 창을 또 열지 않게) */
  let previewed = "";
  let peek = $state<Peek | null>(null);
  let error = $state<string | null>(null);
  let note = $state<string | null>(null);
  let backBtn: HTMLButtonElement | undefined = $state();

  // 파일을 바꾸면 새로 읽고, AI 가 폴더를 바꾸면(tick) 보던 파일을 다시 읽는다
  $effect(() => {
    void tick;
    const at = node.rel;
    error = null;
    api.filePeek(id, at)
      .then((p) => {
        if (at !== node.rel) return;
        peek = p;
        if (p.kind === "page" && previewed !== at) {
          previewed = at;
          preview();
        }
      })
      .catch((e) => at === node.rel && (error = errText(e)));
  });

  $effect(() => {
    void node.rel;
    peek = null;
    note = null;
  });

  $effect(() => {
    backBtn?.focus();
  });

  async function preview() {
    try {
      note = (await api.pagePreview(id, node.rel)) ?? t("미리보기 창에서 열었어요.");
    } catch (e) {
      error = errText(e);
    }
  }

  function key(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.stopPropagation();
      onback();
    }
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<section class="fv" aria-label={t("{name} 보기", { name: node.name })} onkeydown={key}>
  <header class="bar">
    <button class="ib" type="button" bind:this={backBtn} onclick={onback} aria-label={t("파일 목록으로")} title={t("파일 목록으로")}><Icon name="back" /></button>
    <span class="nm" title={node.rel}>{node.name}</span>
    <!-- 이 파일로 묻기(이슈 135): 입력창에 '@경로' 를 넣는다. 보내기는 사용자 -->
    <button class="ask" type="button" onclick={() => ui.fillComposer(id, /\s/.test(node.rel) ? `@"${node.rel}" ` : `@${node.rel} `)} title={t("입력창에 이 파일을 넣어요")}>{t("이 파일로 묻기")}</button>
    <button class="ib" type="button" onclick={() => onopen(node)} aria-label={t("앱에서 열기")} title={t("앱에서 열기")}><Icon name="external" /></button>
    <button class="ib" type="button" onclick={() => api.reveal(id, node.rel).catch((e) => ui.say(errText(e), true))} aria-label={t("Finder 에서 보기")} title={t("Finder 에서 보기")}><Icon name="folder" /></button>
  </header>
  <div class="body">
    {#if error}
      <p class="msg warn">{error}</p>
    {:else if !peek}
      <p class="msg">{t("읽는 중…")}</p>
    {:else if peek.kind === "text"}
      {#if peek.html !== null}<div class="doc"><Markdown html={peek.html} /></div>{:else}<pre class="txt">{peek.text}</pre>{/if}
    {:else if peek.kind === "table"}
      {#if peek.rows.length}
        <div class="tbl">
          <table>
            <thead><tr>{#each peek.rows[0] as c}<th scope="col">{c}</th>{/each}</tr></thead>
            <tbody>
              {#each peek.rows.slice(1) as r}<tr>{#each r as c}<td>{c}</td>{/each}</tr>{/each}
            </tbody>
          </table>
        </div>
      {:else}<p class="msg">{t("빈 표예요.")}</p>{/if}
    {:else if peek.kind === "image"}
      <img class="pic" src={peek.url} alt={node.name} />
    {:else if peek.kind === "office"}
      <p class="msg">{t("문서에서 글만 뽑아 보여 줘요. 모양 그대로 보려면 '앱에서 열기'를 눌러 주세요.")}</p>
      <pre class="txt">{peek.text}</pre>
    {:else if peek.kind === "page"}
      <p class="msg">{note ?? t("미리보기 창을 여는 중…")}</p>
      <button class="btn" type="button" onclick={preview}>{t("미리보기 창 다시 열기")}</button>
    {:else}
      <p class="msg">{peek.reason}</p>
    {/if}
    {#if peek && "cut" in peek && peek.cut}
      <p class="msg cut">{t("파일이 길어 앞부분만 보여 줘요. 전부 보려면 '앱에서 열기'를 눌러 주세요.")}</p>
    {/if}
  </div>
</section>

<style>
  .fv { flex: 1; display: flex; flex-direction: column; min-height: 0; }
  .bar { display: flex; align-items: center; gap: 4px; padding: 0 0 8px; border-bottom: 1px solid var(--border); }
  .nm { flex: 1; min-width: 0; font-weight: 600; color: var(--text-1); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ib {
    display: inline-flex; align-items: center; justify-content: center; width: 28px; height: 28px; flex: none;
    border: 0; border-radius: var(--r-sm); background: none; color: var(--text-2); cursor: pointer;
  }
  .ib:hover { background: var(--surface-hover); color: var(--text-1); }
  .ask { flex: none; padding: 4px 8px; border: 1px solid var(--border); border-radius: var(--r-sm); background: var(--surface); color: var(--text-1); font: inherit; font-size: var(--fs-small); cursor: pointer; white-space: nowrap; }
  .ask:hover { background: var(--surface-hover); }
  .body { flex: 1; overflow: auto; min-height: 0; padding-top: 10px; word-break: keep-all; }
  .msg { color: var(--text-2); margin: 0 0 8px; text-wrap: pretty; }
  .msg.warn { color: var(--danger-text); }
  .msg.cut { color: var(--text-3); margin-top: 8px; }
  .txt {
    margin: 0; white-space: pre-wrap; overflow-wrap: anywhere; color: var(--text-1);
    font: var(--fs-small)/1.5 "SF Mono", Menlo, Consolas, monospace;
  }
  .doc { color: var(--text-1); line-height: 1.6; }
  .tbl { overflow: auto; border: 1px solid var(--border); border-radius: var(--r-md); }
  table { border-collapse: collapse; font-size: var(--fs-small); min-width: 100%; }
  th, td { padding: 4px 8px; border-bottom: 1px solid var(--border); text-align: left; white-space: nowrap; color: var(--text-1); }
  th { position: sticky; top: 0; background: var(--surface); font-weight: 600; }
  .btn { font-weight: 500; font-size: var(--fs-small); color: var(--text-1); background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-md); padding: 8px 12px; cursor: pointer; }
  .pic { max-width: 100%; height: auto; border-radius: var(--r-md); }
</style>
