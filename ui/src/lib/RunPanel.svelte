<script lang="ts">
  // 오른쪽 패널 '실행' 칸(이슈 151). 저장한 실행 단추, 폴더 파일을 보고 제안하는 단추, 처음 한 번 준비, 접어 둔 명령 창.
  // AI 를 거치지 않고 누른 명령만 이 폴더에서 돈다. 출력은 'run-out' 이벤트로 받는다.
  import { listen } from "@tauri-apps/api/event";
  import { tick } from "svelte";
  import { api, errText, type RunButton, type RunOut, type RunPanel } from "../app";
  import { ui } from "./store.svelte";
  import { t } from "../i18n/index.svelte";

  let { id }: { id: string } = $props();

  let panel = $state<RunPanel | null>(null);
  let lines = $state<string[]>([]);
  let running = $state(false);
  let command = $state("");
  let code = $state<number | null>(null);
  let stopped = $state(false);
  let typed = $state("");
  let busy = $state(false);
  let out: HTMLElement | undefined = $state();
  // 엔진이 알려 준 폴더 경로('run-out' 의 folder 와 같은 글). 처음엔 목록의 폴더
  let started = $state("");
  const folder = $derived(started || ui.row(id)?.folder || "");

  const KEEP = 2000;

  async function load() {
    try {
      const p = await api.runPanel(id);
      panel = p;
      lines = p.status.lines;
      running = p.status.running;
      command = p.status.command;
      code = p.status.code;
      stopped = !!command && !running && code === null;
      scroll();
    } catch (e) {
      ui.say(errText(e), true);
    }
  }

  $effect(() => {
    void id;
    load();
  });

  $effect(() => {
    let off: (() => void) | undefined;
    let gone = false;
    listen<RunOut>("run-out", (e) => {
      if (e.payload.folder !== folder) return;
      lines = [...lines, ...e.payload.lines].slice(-KEEP);
      if (e.payload.done) {
        running = false;
        api.runPanel(id).then((p) => {
          code = p.status.code;
          stopped = code === null;
          panel = p;
        }).catch(() => {});
      }
      scroll();
    })
      .then((u) => (gone ? u() : (off = u)))
      .catch(() => {});
    return () => {
      gone = true;
      off?.();
    };
  });

  function scroll() {
    tick().then(() => out && (out.scrollTop = out.scrollHeight));
  }

  async function run(cmd: string) {
    if (running || busy) return;
    busy = true;
    try {
      const f = await api.runStart(id, cmd);
      if (f) started = f;
      lines = [];
      command = cmd.trim();
      running = true;
      code = null;
      stopped = false;
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      busy = false;
    }
  }

  async function stop() {
    await api.runStop(id).catch((e) => ui.say(errText(e), true));
  }

  async function save(buttons: RunButton[], done: string) {
    try {
      const saved = await api.runSave(id, buttons);
      if (panel) {
        panel.buttons = saved;
        panel.suggested = panel.suggested.filter((s) => !saved.some((b) => b.command === s.command));
      }
      ui.say(done);
    } catch (e) {
      ui.say(errText(e), true);
    }
  }

  const keep = (b: RunButton) => save([...(panel?.buttons ?? []), b], t("'{name}' 단추를 두었어요.", { name: b.name }));
  const drop = (b: RunButton) => save((panel?.buttons ?? []).filter((x) => x.command !== b.command), t("'{name}' 단추를 뺐어요.", { name: b.name }));
  function keepTyped() {
    const c = typed.trim();
    if (!c) return;
    keep({ name: c, command: c, prep: false });
  }

  // 처음 한 번 준비(설치 폴더가 없을 때): 저장한 준비 단추, 없으면 제안한 것
  const prep = $derived(panel?.needs_prep ? (panel.buttons.find((b) => b.prep) ?? panel.suggested.find((b) => b.prep)) : undefined);
  const stateText = $derived(
    running ? t("돌고 있어요") : !command ? "" : stopped ? t("멈췄어요") : code === 0 ? t("끝났어요") : t("끝났어요(오류 번호 {code})", { code: code ?? "" }),
  );

  function typedKey(e: KeyboardEvent) {
    if (e.key !== "Enter" || e.isComposing || e.keyCode === 229) return;
    e.preventDefault();
    if (typed.trim()) run(typed);
  }
</script>

<div class="runs">
  {#if prep && !running}
    <div class="prep" role="note">
      <p>{t("처음 한 번 준비가 필요해 보여요. 이 폴더에 필요한 것을 설치해요.")}</p>
      <button class="primary" type="button" title={prep.command} onclick={() => run(prep.command)}>{t("준비하기")}</button>
      <code>{prep.command}</code>
    </div>
  {/if}

  <section aria-labelledby="run-saved">
    <h3 id="run-saved">{t("실행 단추")}</h3>
    {#if panel && !panel.buttons.length}
      <p class="empty">{t("아직 단추가 없어요. 아래 제안에서 고르거나 명령 창에서 만들 수 있어요.")}</p>
    {/if}
    <ul>
      {#each panel?.buttons ?? [] as b (b.command)}
        <li>
          <button class="run" type="button" title={b.command} disabled={running || busy} onclick={() => run(b.command)}>
            <span class="nm">{b.name}</span>
            <code>{b.command}</code>
          </button>
          <button class="x" type="button" title={t("단추 빼기")} aria-label={t("{name} 단추 빼기", { name: b.name })} onclick={() => drop(b)}>✕</button>
        </li>
      {/each}
    </ul>
  </section>

  {#if panel?.suggested.length}
    <section aria-labelledby="run-suggest">
      <h3 id="run-suggest">{t("이 폴더에 맞는 단추")}</h3>
      <p class="hint">{t("폴더 파일을 보고 골랐어요. '두기'를 눌러야 단추가 돼요.")}</p>
      <ul>
        {#each panel.suggested as s (s.command)}
          <li class="sug">
            <span class="txt"><span class="nm">{s.name}</span><code>{s.command}</code></span>
            <button class="link" type="button" aria-label={t("{name} 단추로 두기", { name: s.name })} onclick={() => keep(s)}>{t("두기")}</button>
          </li>
        {/each}
      </ul>
    </section>
  {/if}

  <details class="cmd">
    <summary>{t("명령 창(고급)")}</summary>
    <p class="hint">{t("적은 명령을 이 폴더에서 바로 돌려요. AI 를 거치지 않고, 파일을 바꾸는 명령이면 실제로 바뀌어요.")}</p>
    <input type="text" bind:value={typed} onkeydown={typedKey} placeholder={t("예: npm run build")} aria-label={t("돌릴 명령")} spellcheck="false" autocomplete="off" />
    <div class="row">
      <button class="primary" type="button" disabled={!typed.trim() || running || busy} onclick={() => run(typed)}>{t("돌리기")}</button>
      <button class="link" type="button" disabled={!typed.trim()} onclick={keepTyped}>{t("단추로 두기")}</button>
    </div>
  </details>

  {#if command}
    <section class="out" aria-labelledby="run-out">
      <div class="oh">
        <h3 id="run-out"><code>{command}</code></h3>
        <span class="st" class:bad={!running && !stopped && code !== 0} role="status">{stateText}</span>
        {#if running}<button class="link" type="button" onclick={stop}>{t("멈추기")}</button>{/if}
      </div>
      <!-- 긴 결과를 키보드로도 스크롤하려고 초점을 받게 한다 -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <pre bind:this={out} aria-label={t("실행 결과")} tabindex="0">{lines.join("\n")}</pre>
    </section>
  {/if}
</div>

<style>
  .runs { display: flex; flex-direction: column; gap: 14px; padding: 0 2px 4px 4px; word-break: keep-all; }
  h3 { margin: 0 0 6px; font-size: var(--fs-small); font-weight: 600; color: var(--text-2); }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 4px; }
  li { display: flex; align-items: center; gap: 4px; }
  code { font: var(--fs-tiny)/1.45 "SF Mono", Menlo, Consolas, monospace; color: var(--text-3); overflow-wrap: anywhere; word-break: break-all; }
  .nm { color: var(--text-1); }
  .link { border: 0; background: none; padding: 0; color: var(--accent-text); cursor: pointer; font: inherit; }
  .link:disabled { color: var(--text-3); cursor: default; }
  .run {
    flex: 1; min-width: 0; display: flex; flex-direction: column; align-items: flex-start; gap: 2px; padding: 6px 8px; text-align: left;
    border: 1px solid var(--border); border-radius: var(--r-md); background: var(--surface); font: inherit; cursor: pointer;
  }
  .run:hover:not(:disabled) { background: var(--surface-hover); }
  .run:disabled { cursor: default; opacity: 0.6; }
  .x { flex: none; width: 24px; height: 24px; border: 0; background: none; color: var(--text-3); border-radius: var(--r-sm); cursor: pointer; }
  .x:hover { background: var(--surface-hover); color: var(--text-1); }
  .sug { justify-content: space-between; padding: 4px 2px; }
  .txt { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .empty, .hint { margin: 0 0 6px; color: var(--text-3); text-wrap: pretty; }
  .prep { display: flex; flex-wrap: wrap; align-items: center; gap: 6px 10px; padding: 8px 10px; border-radius: var(--r-md); background: var(--accent-soft); color: var(--accent-text); }
  .prep p { margin: 0; flex: 1 1 100%; }
  .primary { border: 0; border-radius: var(--r-sm); padding: 4px 10px; background: var(--primary); color: var(--text-on-primary); font: inherit; cursor: pointer; }
  .primary:disabled { background: var(--primary-disabled); cursor: default; }
  .cmd summary { cursor: pointer; color: var(--text-2); }
  .cmd[open] summary { margin-bottom: 6px; }
  .cmd input {
    width: 100%; box-sizing: border-box; padding: 6px 8px; border: 1px solid var(--border); border-radius: var(--r-sm);
    background: var(--surface); color: var(--text-1); font: var(--fs-tiny)/1.45 "SF Mono", Menlo, Consolas, monospace;
  }
  .row { display: flex; align-items: center; gap: 12px; margin-top: 6px; }
  .oh { display: flex; flex-wrap: wrap; align-items: baseline; gap: 4px 10px; }
  .oh h3 { margin: 0; flex: 1 1 100%; }
  .st { color: var(--text-2); }
  .st.bad { color: var(--danger); }
  pre {
    margin: 6px 0 0; max-height: 320px; overflow: auto; padding: 8px; border-radius: var(--r-sm); background: var(--surface);
    border: 1px solid var(--border); font: var(--fs-tiny)/1.45 "SF Mono", Menlo, Consolas, monospace; color: var(--text-1); white-space: pre-wrap; word-break: break-all;
  }
</style>
