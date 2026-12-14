<script lang="ts">
  // 대화 한 개: 위쪽 줄(폴더·결과 공유·답 복사·내보내기), 말풍선 목록, 입력창, 오른쪽 파일 패널.
  import { api, errText, type Conversation, type ServiceId } from "../app";
  import AiTurn from "./AiTurn.svelte";
  import Composer from "./Composer.svelte";
  import RightPanel from "./RightPanel.svelte";
  import RevertBox from "./RevertBox.svelte";
  import { serviceOf } from "./ServiceIcon.svelte";
  import Thumb from "./Thumb.svelte";
  import { ui } from "./store.svelte";
  import { group } from "./turns";

  let { id }: { id: string } = $props();
  let conv = $state<Conversation | null>(null);
  let missing = $state(false);
  let thread: HTMLDivElement | undefined = $state();
  let reverting = $state(false);
  let sharing = $state(false);
  let width = $state(1280);
  let composer: Composer | undefined = $state();
  let stick = true;

  const tick = $derived(ui.ticks[id] ?? 0);
  const turns = $derived(conv ? group(conv.messages) : []);
  const busy = $derived(!!conv?.live);
  const showFiles = $derived(width >= 1100 && (ui.prefs.files_open ?? true));

  async function load() {
    try {
      const c = await api.conversation(id);
      stick = !thread || thread.scrollHeight - thread.scrollTop - thread.clientHeight < 80;
      conv = c;
      missing = false;
      if (stick) queueMicrotask(() => thread && (thread.scrollTop = thread.scrollHeight));
    } catch {
      missing = true;
    }
  }

  $effect(() => {
    void tick;
    void id;
    load();
  });

  // 끌어다 놓은 파일은 지금 보는 대화의 첨부로(F16)
  $effect(() => {
    let off: (() => void) | undefined;
    let gone = false;
    import("@tauri-apps/api/webview")
      .then(({ getCurrentWebview }) =>
        getCurrentWebview().onDragDropEvent((e) => {
          if (e.payload.type === "drop" && ui.active === id) composer?.add(e.payload.paths);
        }),
      )
      .then((u) => (gone ? u() : (off = u)))
      .catch(() => {});
    return () => {
      gone = true;
      off?.();
    };
  });

  async function send(text: string, files: string[], meta: { service: ServiceId; model: string | null; label: string; effort: string }) {
    try {
      await api.send({ id, text, service: meta.service, model: meta.model, model_label: meta.label, effort: meta.effort, files });
      stick = true;
      return true;
    } catch (e) {
      ui.say(errText(e), true);
      return false;
    }
  }

  async function copyLast() {
    const last = conv?.messages.findLast((m) => m.kind === "answer");
    if (!last) return ui.say("복사할 답이 아직 없어요.", true);
    try {
      await navigator.clipboard.writeText(last.body);
      ui.say("마지막 답을 복사했어요.");
    } catch {
      ui.say("복사하지 못했어요.", true);
    }
  }

  async function exportChat() {
    try {
      const p = await api.exportChat(id);
      if (p) ui.say(`내보냈어요: ${p}`);
    } catch (e) {
      ui.say(errText(e), true);
    }
  }

  async function chooseFolder() {
    const f = await api.pickFolder().catch(() => null);
    if (f) ui.startIn(f);
  }
</script>

<svelte:window bind:innerWidth={width} />

{#if missing}
  <div class="gone"><p>이 대화를 찾지 못했어요. 목록에서 지워졌을 수 있어요.</p></div>
{:else if conv}
  <div class="body">
    <div class="center">
      <div class="bar">
        <button class="chip" type="button" title={conv.folder} onclick={() => api.reveal(id).catch((e) => ui.say(errText(e), true))}>
          <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M1.5 4.5a1 1 0 0 1 1-1h3.6l1.4 1.5h6a1 1 0 0 1 1 1v6.5a1 1 0 0 1-1 1h-11a1 1 0 0 1-1-1z" fill="none" stroke="currentColor" stroke-width="1.3"/></svg>
          {conv.folder_name}
        </button>
        <span class="sp"></span>
        <button class="btn ghost" type="button" onclick={() => (sharing = true)}>결과 공유</button>
        <button class="btn ghost" type="button" onclick={copyLast}>답변 복사</button>
        <button class="btn ghost" type="button" onclick={exportChat}>내보내기</button>
        {#if width >= 1100 && !showFiles}
          <button class="btn ghost" type="button" onclick={() => ui.setPref("files_open", true)} title="오른쪽 패널 열기">‹ 패널</button>
        {/if}
      </div>
      {#if !conv.folder_ok}
        <div class="warn" role="alert">
          폴더를 찾지 못했어요. 옮겼거나 지웠다면 폴더를 다시 골라 새 대화를 시작해 주세요.
          <button class="link" type="button" onclick={chooseFolder}>폴더 고르기</button>
        </div>
      {/if}
      <div class="thread" bind:this={thread}>
        {#if !conv.messages.length && !conv.live}
          <div class="hello">
            <h2>'{conv.folder_name}' 폴더에서 무엇을 할까요?</h2>
            <p>질문에는 바로 답하고, 파일을 바꿔야 하면 계획을 먼저 보여 드려요. 확인하기 전에는 아무것도 바꾸지 않아요.</p>
          </div>
        {/if}
        {#each turns as t, i}
          {#if t.mine}
            <div class="mine">
              <div class="b">{t.mine.body}</div>
              {#if t.mine.files.length}
                <div class="thumbs">{#each t.mine.files as f}<Thumb {id} file={f} size={88} />{/each}</div>
              {/if}
              <div class="meta">{t.mine.meta}</div>
            </div>
          {/if}
          <AiTurn {id} turn={t.ai} live={i === turns.length - 1 ? conv.live : null} last={i === turns.length - 1}
            canRevert={conv.can_revert && !busy} folderName={conv.folder_name} onrevert={() => (reverting = true)}
            service={serviceOf(t.mine?.meta, ui.prefs.service ?? "Claude Code")} />
        {/each}
      </div>
      <Composer bind:this={composer} {id} {busy} draft={conv.draft} attaching={conv.attaching}
        onsend={send} onstop={() => api.stop(id)} />
    </div>
    {#if showFiles}
      <RightPanel {id} marks={conv.marks} {tick} onclose={() => ui.setPref("files_open", false)} />
    {/if}
  </div>
  {#if reverting}<RevertBox {id} onclose={() => (reverting = false)} />{/if}
  {#if sharing}
    {#await import("./ShareBox.svelte") then m}
      <m.default {id} onclose={() => (sharing = false)} />
    {/await}
  {/if}
{/if}

<style>
  .body { flex: 1; display: flex; min-height: 0; }
  .center { flex: 1; display: flex; flex-direction: column; min-width: 0; }
  .bar { display: flex; align-items: center; gap: 4px; padding: 12px 28px 8px; }
  .chip {
    border: 1px solid var(--border); border-radius: 16px; padding: 6px 12px; font-size: var(--fs-small); font-weight: 500;
    display: flex; gap: 6px; align-items: center; background: none; cursor: pointer; max-width: 320px;
    overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
  }
  .chip:hover { background: var(--surface-hover); }
  .chip svg { width: 14px; height: 14px; flex: none; color: var(--text-3); }
  .sp { flex: 1; }
  .btn.ghost {
    font-size: var(--fs-small); background: transparent; border: 1px solid transparent; color: var(--text-2);
    border-radius: var(--r-md); padding: 7px 10px; cursor: pointer;
  }
  .btn.ghost:hover { background: var(--surface-hover); }
  .warn { margin: 0 28px 8px; padding: 8px 12px; border: 1px solid var(--danger); border-radius: var(--r-md); color: var(--danger); font-size: var(--fs-small); }
  .link { border: 0; background: none; padding: 0; color: var(--accent-text); cursor: pointer; text-decoration: underline; font-size: var(--fs-small); }
  .thread { flex: 1; overflow-y: auto; padding: 8px 28px 16px; display: flex; flex-direction: column; gap: 16px; min-height: 0; }
  .hello { margin: auto; max-width: 460px; text-align: center; color: var(--text-2); }
  .hello h2 { margin: 0 0 8px; font-size: var(--fs-window); color: var(--text-1); text-wrap: balance; }
  .hello p { margin: 0; text-wrap: pretty; }
  .mine { align-self: flex-end; max-width: 560px; display: flex; flex-direction: column; align-items: flex-end; gap: 4px; }
  .mine .b {
    background: var(--bubble); border-radius: var(--r-xl) var(--r-xl) var(--r-xs) var(--r-xl); padding: 10px 14px;
    white-space: pre-wrap; overflow-wrap: anywhere;
  }
  .thumbs { display: flex; gap: 6px; flex-wrap: wrap; justify-content: flex-end; }
  .meta { font-size: var(--fs-tiny); color: var(--text-3); }
  .gone { margin: auto; color: var(--text-2); }
</style>
