<script lang="ts">
  // 파일 하나의 바뀐 내용. 글은 바뀐 곳만 '3,800원 → 4,000원'처럼 보이고(이슈 443), 원하면 줄 단위 비교(이슈 206)로 바꿔 본다.
  // 사진은 전후를 나란히.
  // 자료는 Rust snapshot::compare 가 마지막 변경의 사본과 지금 파일로 만든다.
  import { tick } from "svelte";
  import { api, errText, type FileDiff } from "../app";
  import { t, tk } from "../i18n/index.svelte";
  import { findSpots, sortOf, visible } from "./spots";

  let { id, path, oncount, onpreview }: {
    id: string; path: string;
    /** 바뀐 곳 수(글로 보여 준 것만). 셀 수 없으면 null */
    oncount?: (n: number | null) => void;
    /** 모양만 바뀐 파일에서 결과를 미리 볼 수 있으면 */
    onpreview?: () => void;
  } = $props();
  let diff = $state<FileDiff | null>(null);
  let error = $state<string | null>(null);
  let byLine = $state(false);
  let whole = $state(false);

  $effect(() => {
    const at = path;
    diff = null;
    error = null;
    api.changeDiff(id, at)
      .then((d) => at === path && (diff = d))
      .catch((e) => at === path && (error = errText(e)));
  });

  const SHOW = 6;
  let list: HTMLElement | undefined = $state();
  const found = $derived(diff?.kind === "text" && !diff.same ? findSpots(path, diff.hunks, diff.cut) : null);
  // 두 곳만 더 있으면 접지 않는다
  const seen = $derived(!found ? [] : whole || found.spots.length <= SHOW + 2 ? found.spots : found.spots.slice(0, SHOW));
  const sort = $derived(sortOf(path));

  // 누른 버튼이 사라지니 새로 나온 첫 줄로 초점을 옮긴다(안 옮기면 Esc·Tab 이 창 밖으로 샌다)
  async function showAll() {
    whole = true;
    await tick();
    (list?.children[SHOW] as HTMLElement | undefined)?.focus();
  }

  $effect(() => {
    if (diff) oncount?.(found?.spots.length && diff.kind === "text" && !diff.cut ? found.spots.length : null);
  });

  const KIND = { mod: tk("수정##상태"), add: tk("추가##상태"), del: tk("삭제##상태") } as const;
  const QUIET = {
    style: tk("색·크기·배치를 정하는 파일이라 글로 보여 드릴 내용이 없어요."),
    code: tk("글로 풀어 보여 드리기 어려운 곳이 바뀌었어요."),
    text: tk("글머리표·번호·빈칸처럼 눈에 잘 띄지 않는 곳이 바뀌었어요."),
  } as const;
  const ALSO = {
    code: tk("이 밖에 글로 풀어 보여 드리기 어려운 곳도 바뀌었어요."),
    text: tk("이 밖에 글머리표·번호·빈칸처럼 눈에 잘 띄지 않는 곳도 바뀌었어요."),
  } as const;
  const written = $derived(sort === "text" || sort === "table");
  const prose = $derived(written && !found?.unread);
  const quiet = $derived(sort === "style" ? QUIET.style : prose ? QUIET.text : QUIET.code);
  const sign = { same: " ", del: "−", add: "+" } as const;
  const said = { same: "", del: tk("지운 줄"), add: tk("추가한 줄") } as const;
</script>

<div class="dv">
  {#if error}
    <p class="msg warn">{error}</p>
  {:else if !diff}
    <p class="msg">{t("비교 중…")}</p>
  {:else if diff.kind === "text"}
    {#if diff.office}<p class="msg">{t("문서에서 글만 뽑아 비교했어요. 모양 바뀜은 보이지 않아요.")}</p>{/if}
    {#if diff.same && diff.cut}
      <p class="msg">{t("앞부분에서는 바뀐 글을 찾지 못했어요. 뒤쪽은 파일을 열어 확인해 주세요.")}</p>
    {:else if diff.same}
      <p class="msg">{t("글은 그대로예요. 저장 시각만 바뀌었을 수 있어요.")}</p>
    {:else if found && !byLine}
      {#if seen.length}
        <ul class="spots" bind:this={list}>
          {#each seen as s}
            <li class={s.kind} tabindex="-1">
              <span class="k">{t(KIND[s.kind])}</span>
              {#if "text" in s}
                <span class="v">{#if s.kind === "del"}<del>{s.text}</del>{:else}<ins>{s.text}</ins>{/if}</span>
              {:else if "before" in s}
                <span class="v two">
                  <span class="w">{t("전")}</span><span class="was">{s.before}</span>
                  <span class="w">{t("지금")}</span><ins>{s.after}</ins>
                </span>
              {:else}
                <span class="v">{#each s.pieces as p, i}{#if p.op === "same"}{p.text}{:else if p.op === "del"}<del>{p.text}</del>{#if s.pieces[i + 1]?.op === "add"}<svg class="ar" viewBox="0 0 16 10" role="img" aria-label={t("바뀐 뒤")}><path d="M1 5h12M9.5 1.5 13 5l-3.5 3.5" /></svg>{/if}{:else}<ins>{p.text}</ins>{/if}{/each}</span>
              {/if}
            </li>
          {/each}
        </ul>
        {#if found.quiet || found.unread}<p class="msg">{t(prose ? ALSO.text : ALSO.code)}</p>{/if}
      {:else}
        <p class="msg">{t(quiet)}</p>
      {/if}
    {:else}
      {#each diff.hunks as hunk, h}
        {#if h > 0}<div class="gap" aria-hidden="true">⋯</div>{/if}
        <div class="hunk" role="table" aria-label={t("바뀐 곳 {n}", { n: h + 1 })}>
          {#each hunk as l}
            <div class="ln {l.op}" role="row">
              <span class="no" role="cell">{l.old ?? ""}</span>
              <span class="no" role="cell">{l.new ?? ""}</span>
              <span class="sg" role="cell" aria-label={said[l.op] ? t(said[l.op]) : ""}>{sign[l.op]}</span>
              <span class="tx" role="cell">{visible(l.text)}</span>
            </div>
          {/each}
        </div>
      {/each}
    {/if}
    {#if diff.cut && !diff.same}<p class="msg cut">{t("바뀐 곳이 많거나 파일이 길어 앞부분만 보여 줘요.")}</p>{/if}
    {#if found}
      <p class="more">
        {#if !byLine && seen.length < found.spots.length}<button type="button" onclick={showAll}>{t("나머지 {n}곳 보기", { n: found.spots.length - seen.length })}</button>{/if}
        {#if !byLine && onpreview && !written && !found.spots.length}<button type="button" onclick={onpreview}>{t("미리보기")}</button>{/if}
        <button type="button" aria-label={byLine ? t("{path} 바뀐 곳만 보기", { path }) : t("{path} 줄 단위로 보기", { path })} onclick={() => (byLine = !byLine)}>{byLine ? t("바뀐 곳만 보기") : t("줄 단위로 보기")}</button>
      </p>
    {/if}
  {:else if diff.kind === "image"}
    <div class="pics">
      <figure>
        <figcaption>{t("바꾸기 전")}</figcaption>
        {#if diff.before}<img src={diff.before} alt={t("{path} 바꾸기 전", { path })} />{:else}<p class="msg">{t("없던 사진이에요.")}</p>{/if}
      </figure>
      <figure>
        <figcaption>{t("지금")}</figcaption>
        {#if diff.after}<img src={diff.after} alt={t("{path} 지금", { path })} />{:else}<p class="msg">{t("지운 사진이에요.")}</p>{/if}
      </figure>
    </div>
  {:else}
    <p class="msg">{diff.reason}</p>
  {/if}
</div>

<style>
  .dv { display: flex; flex-direction: column; gap: 6px; min-width: 0; }
  .msg { margin: 0; color: var(--text-2); text-wrap: pretty; word-break: keep-all; }
  .spots { list-style: none; margin: 0; padding: 0; word-break: keep-all; }
  .spots li { display: flex; gap: 10px; align-items: baseline; padding: 8px 2px; border-top: 1px solid var(--border); }
  .spots li:last-child { border-bottom: 1px solid var(--border); }
  .k { flex: none; min-width: 3em; font-size: var(--fs-small); color: var(--text-3); }
  .del .k { color: var(--danger-text); }
  .v { min-width: 0; overflow-wrap: anywhere; color: var(--text-1); font-variant-numeric: tabular-nums; }
  .two { display: grid; grid-template-columns: max-content 1fr; gap: 2px 10px; align-items: baseline; }
  .w { font-size: var(--fs-small); color: var(--text-3); }
  .was, .spots del { color: var(--text-3); }
  .spots del, .spots ins, .was { unicode-bidi: isolate; }
  .spots del { text-decoration-thickness: 1px; }
  .spots ins { text-decoration: none; font-weight: 600; }
  .ar { width: 16px; height: 10px; margin: 0 7px; fill: none; stroke: var(--text-3); stroke-width: 1.5; stroke-linecap: round; stroke-linejoin: round; }
  .more { margin: 2px 0 0; display: flex; flex-wrap: wrap; gap: 4px 16px; }
  .more button { border: 0; background: none; padding: 4px 0; color: var(--text-2); font: inherit; font-size: var(--fs-small); text-decoration: underline; text-underline-offset: 3px; text-decoration-color: var(--border-strong); cursor: pointer; }
  .more button:hover { color: var(--text-1); }
  .more button:focus-visible { outline: 2px solid var(--focus); outline-offset: 2px; }
  .msg.warn { color: var(--danger-text); }
  .msg.cut { color: var(--text-3); }
  .hunk { border: 1px solid var(--border); border-radius: var(--r-md); overflow-x: auto; }
  .ln {
    display: grid; grid-template-columns: 3.2em 3.2em 1.4em 1fr; min-width: max-content;
    font: var(--fs-small)/1.55 "SF Mono", Menlo, Consolas, monospace; color: var(--text-1);
  }
  .ln.del { background: var(--danger-soft); }
  .ln.add { background: var(--success-soft); }
  .no { color: var(--text-3); text-align: right; padding-right: 8px; user-select: none; }
  .sg { color: var(--text-2); user-select: none; }
  .ln.del .no, .ln.add .no { color: var(--text-2); }
  .ln.del .sg { color: var(--danger-text); }
  .ln.add .sg { color: var(--success-text); }
  .tx { white-space: pre; padding-right: 10px; }
  .gap { color: var(--text-3); text-align: center; line-height: 1; }
  .pics { display: grid; grid-template-columns: repeat(auto-fit, minmax(160px, 1fr)); gap: 10px; }
  figure { margin: 0; display: flex; flex-direction: column; gap: 4px; }
  figcaption { font-size: var(--fs-small); color: var(--text-2); }
  img { max-width: 100%; height: auto; border-radius: var(--r-md); border: 1px solid var(--border); }
</style>
