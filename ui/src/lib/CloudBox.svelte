<script lang="ts">
  import More from "./More.svelte";
  import { t } from "../i18n/index.svelte";
  // 클라우드로 넘기기(이슈 157): 이 폴더의 일을 Claude Code 클라우드로 넘기고, 끝나면 클라우드가 GitHub 에 올린 갈래를 가져온다.
  // 넘기기 전에 남은 준비를 쉬운 말로 보여 주고, 남았으면 넘기기 단추 대신 다시 확인 단추를 둔다.
  import { api, errText, type CloudBranch, type CloudState } from "../app";
  import { ago } from "./time";
  import { ui } from "./store.svelte";

  let { id, onclose }: { id: string; onclose: () => void } = $props();
  let st = $state<CloudState | null>(null);
  let task = $state("");
  let busy = $state<"" | "check" | "send" | "fetch" | "take">("");
  let branches = $state<CloudBranch[] | null>(null);
  const now = () => Math.floor(Date.now() / 1000);

  async function load() {
    busy = "check";
    try {
      st = await api.cloudState(id);
    } catch (e) {
      ui.say(errText(e), true);
      onclose();
    } finally {
      busy = "";
    }
  }
  $effect(() => {
    void load();
  });

  // 클라우드가 GitHub 저장소에 못 들어가면 claude.ai 에서 잇는 단추를 보인다(이슈 404, 터미널의 /web-setup 대신)
  let needGh = $state(false);
  async function send() {
    busy = "send";
    try {
      const h = await api.cloudSend(id, task);
      task = "";
      needGh = false;
      ui.say(t("클라우드로 넘겼어요. 진행은 claude.ai 에서 볼 수 있어요."));
      st = await api.cloudState(id).catch(() => (st ? { ...st, list: [h, ...st.list] } : st));
    } catch (e) {
      const text = errText(e);
      needGh = text.includes("claude.ai/code");
      if (!needGh) ui.say(text, true); // GitHub 연결 문제는 아래 글과 단추 하나로
    } finally {
      busy = "";
    }
  }

  async function fetchBranches() {
    busy = "fetch";
    try {
      branches = await api.cloudBranches(id);
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      busy = "";
    }
  }

  async function take(name: string) {
    busy = "take";
    try {
      ui.say(await api.cloudTake(id, name));
      ui.msgTicks[id] = (ui.msgTicks[id] ?? 0) + 1;
      branches = await api.cloudBranches(id).catch(() => branches);
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      busy = "";
    }
  }

  const open = (url: string) => api.openUrl(url).catch((e) => ui.say(errText(e), true));
  const ready = $derived(!!st && st.problems.length === 0);
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && !e.defaultPrevented && onclose()} />

<div class="veil" role="presentation" onclick={onclose}>
  <div class="box" role="dialog" aria-modal="true" aria-label={t("클라우드로 넘기기")} tabindex="-1"
    onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.key === "Escape" && (e.preventDefault(), onclose())}>
    <h2>{t("클라우드로 넘기기")}</h2>
    {#if !st}
      <p>{t("준비가 됐는지 살펴보는 중이에요.")}</p>
    {:else}
      <p><More text={t("이 폴더의 일을 Claude Code 클라우드로 넘겨요. 맥을 덮어도 클라우드에서 계속하고, 진행은 claude.ai 에서 볼 수 있어요.")} /></p>
      {#if ready}
        <p><More text={t("클라우드는 GitHub 에 올린 '{branch}' 브랜치에서 시작해요. 끝나면 GitHub 에 새 브랜치로 올려요.", { branch: st.branch ?? "" })} /></p>
        <label class="field">
          <span>{t("클라우드에서 할 일")}</span>
          <textarea rows="3" maxlength="4000" bind:value={task} placeholder={t("예: 메뉴판에 가격을 넣고 모바일에서도 보기 좋게 바꿔 줘")}></textarea>
        </label>
        <div class="acts">
          <button class="btn" type="button" onclick={onclose}>{t("닫기")}</button>
          <button class="btn primary" type="button" disabled={!!busy || !task.trim()} onclick={send}>{busy === "send" ? t("넘기는 중") : t("클라우드로 넘기기")}</button>
        </div>
        {#if needGh}
          <p class="warn">{t("클라우드가 GitHub 저장소에 들어가지 못했어요. claude.ai/code 에서 GitHub 를 연결하고 이 저장소를 허용한 뒤 다시 넘겨 주세요.")}</p>
          <div class="acts"><button class="btn" type="button" onclick={() => open("https://claude.ai/code")}>{t("claude.ai 에서 GitHub 연결")}</button></div>
        {/if}
      {:else}
        <p class="warn">{t("넘기기 전에 해 주셔야 하는 것 {n}개", { n: st.problems.length })}</p>
        <ul class="todo">{#each st.problems as p (p)}<li>{p}</li>{/each}</ul>
        <div class="acts">
          <button class="btn" type="button" onclick={onclose}>{t("닫기")}</button>
          <button class="btn primary" type="button" disabled={!!busy} onclick={load}>{busy === "check" ? t("확인 중") : t("다시 확인")}</button>
        </div>
      {/if}

      {#if st.list.length}
        <h3>{t("넘긴 일")}</h3>
        <ul class="rows">
          {#each st.list as h (h.id)}
            <li>
              <span class="what">
                <span class="task">{h.task}</span>
                <span class="sub">{h.branch ? t("{ago} ('{branch}' 브랜치에서)", { ago: ago(Math.floor(h.at / 1000), now()), branch: h.branch }) : ago(Math.floor(h.at / 1000), now())}</span>
              </span>
              <button class="btn" type="button" onclick={() => open(h.url)}>{t("클라우드에서 보기")}</button>
            </li>
          {/each}
        </ul>
      {/if}

      <h3>{t("결과 가져오기")}</h3>
      <p>{t("클라우드가 GitHub 에 올린 브랜치를 받아 그 브랜치로 옮겨요. 지금 브랜치는 그대로 남아요.")}</p>
      {#if branches}
        {#if branches.length}
          <ul class="rows">
            {#each branches as b (b.name)}
              <li>
                <span class="what">
                  <code class="task">{b.name}</code>
                  <span class="sub">{b.subject || t("설명 없음")} ({ago(b.at, now())})</span>
                </span>
                {#if b.current}
                  <span class="here">{t("지금 브랜치")}</span>
                {:else}
                  <button class="btn" type="button" disabled={!!busy} onclick={() => take(b.name)}>{t("이 브랜치로 옮기기")}</button>
                {/if}
              </li>
            {/each}
          </ul>
        {:else}
          <p class="sub">{t("클라우드가 올린 브랜치가 아직 없어요. 클라우드에서 일이 끝나면 다시 가져와 주세요.")}</p>
        {/if}
      {/if}
      <div class="acts">
        <button class="btn" type="button" disabled={!!busy} onclick={fetchBranches}>{busy === "fetch" ? t("받는 중") : branches ? t("다시 가져오기") : t("가져오기")}</button>
      </div>
    {/if}
  </div>
</div>

<style>
  .veil { position: fixed; inset: 0; z-index: 40; display: grid; place-items: center; background: color-mix(in srgb, var(--text-1) 35%, transparent); }
  .box { width: min(560px, 92vw); max-height: 82vh; overflow-y: auto; display: flex; flex-direction: column; gap: 10px; background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-lg); padding: 18px 20px; word-break: keep-all; }
  h2 { margin: 0; font-size: var(--fs-section); }
  h3 { margin: 6px 0 0; font-size: var(--fs-body); color: var(--text-1); }
  p { margin: 0; color: var(--text-2); text-wrap: pretty; }
  .warn { color: var(--danger); font-weight: 500; }
  .todo { margin: 0; padding-left: 18px; display: flex; flex-direction: column; gap: 4px; color: var(--text-1); }
  .field { display: flex; flex-direction: column; gap: 6px; color: var(--text-2); font-size: var(--fs-small); }
  textarea { font: inherit; font-size: var(--fs-body); color: var(--text-1); background: var(--bg); border: 1px solid var(--border); border-radius: var(--r-md); padding: 8px 10px; resize: vertical; }
  textarea:focus-visible { outline: 2px solid var(--focus); outline-offset: 0; }
  .rows { margin: 0; padding: 0; list-style: none; display: flex; flex-direction: column; gap: 6px; }
  .rows li { display: flex; align-items: center; flex-wrap: wrap; gap: 8px; padding: 8px 10px; border: 1px solid var(--border); border-radius: var(--r-md); }
  .what { flex: 1 1 14em; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .task { color: var(--text-1); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  code.task { font: var(--fs-small)/1.4 "SF Mono", Menlo, monospace; white-space: normal; overflow-wrap: anywhere; }
  .sub { color: var(--text-3); font-size: var(--fs-small); }
  .here { color: var(--text-3); font-size: var(--fs-small); }
  .acts { display: flex; justify-content: flex-end; flex-wrap: wrap; gap: 8px; margin-top: 4px; }
  .btn { font-weight: 500; font-size: var(--fs-small); color: var(--text-1); background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-md); padding: 8px 12px; cursor: pointer; }
  .btn.primary { background: var(--primary); color: var(--text-on-primary); border-color: var(--primary); }
  .btn:disabled { opacity: .5; cursor: default; }
</style>
