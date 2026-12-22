<script lang="ts">
  // AI 답 HTML 을 넣는 유일한 곳(설계서 S6, check-security). html 은 Rust markdown.rs 가 만든 것만 받는다:
  // 원문 HTML 은 글자로 바뀌어 있고, 링크는 http·https·mailto 만 남아 있다.
  // 링크를 누르면 창 안에서 열지 않고 기본 브라우저로 연다.
  import { api } from "./app";

  let { html }: { html: string } = $props();

  function click(e: MouseEvent) {
    const a = (e.target as HTMLElement).closest("a");
    if (!a) return;
    e.preventDefault();
    const href = a.getAttribute("href") ?? "";
    if (/^https?:\/\//i.test(href)) api.openUrl(href).catch(() => {});
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="md" onclick={click}>{@html html}</div>

<style>
  .md { overflow-wrap: anywhere; }
  .md :global(p) { margin: 0 0 8px; }
  .md :global(p:last-child) { margin-bottom: 0; }
  .md :global(strong) { font-weight: 700; }
  .md :global(code) {
    font: var(--fs-small)/1.4 "SF Mono", Menlo, Consolas, monospace;
    background: var(--surface-hover); border-radius: var(--r-xs); padding: 1px 5px;
  }
  .md :global(pre) {
    background: var(--surface-hover); border-radius: var(--r-md); padding: 10px 12px;
    overflow-x: auto; margin: 8px 0;
  }
  .md :global(pre code) { background: none; padding: 0; white-space: pre; }
  .md :global(ol), .md :global(ul) { margin: 4px 0 8px; padding-left: 20px; }
  .md :global(li) { margin: 2px 0; }
  .md :global(h1), .md :global(h2), .md :global(h3), .md :global(h4) {
    font-size: var(--fs-section); margin: 12px 0 6px; text-wrap: balance;
  }
  .md :global(blockquote) { margin: 8px 0; padding-left: 10px; border-left: 2px solid var(--border-strong); color: var(--text-2); }
  .md :global(table) { border-collapse: collapse; margin: 8px 0; font-size: var(--fs-small); width: 100%; display: block; overflow-x: auto; }
  .md :global(th), .md :global(td) {
    border-bottom: 1px solid var(--border); padding: 6px 20px 6px 0; text-align: left; vertical-align: top; min-width: 5em;
  }
  .md :global(th) { font-weight: 600; }
  .md :global(table code) { background: none; padding: 0; }
  .md :global(a) { color: var(--text-1); text-decoration: underline; text-underline-offset: 3px; text-decoration-color: var(--text-3); cursor: pointer; }
  .md :global(hr) { border: none; border-top: 1px solid var(--border); margin: 10px 0; }
</style>
