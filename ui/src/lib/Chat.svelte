<script lang="ts">
  // 대화 한 개: 말풍선 목록, 입력창, 오른쪽 패널. 공유·내보내기는 왼쪽 목록 ⋯ 메뉴, 답 복사는 말풍선마다(2026-12-14 사용자: 위쪽 버튼 줄은 필요 없음).
  import { api, errText, type Conversation, type Linked, type ServiceId } from "../app";
  import { speaker } from "./speak.svelte";
  import AiTurn from "./AiTurn.svelte";
  import Composer from "./Composer.svelte";
  import RightPanel from "./RightPanel.svelte";
  import RevertBox from "./RevertBox.svelte";
  import RevertToBox from "./RevertToBox.svelte";
  import ChangesBox from "./ChangesBox.svelte";
  import QueueStrip from "./QueueStrip.svelte";
  import ResendBox from "./ResendBox.svelte";
  import { serviceOf } from "./ServiceIcon.svelte";
  import Thumb from "./Thumb.svelte";
  import { ui } from "./store.svelte";
  import { chatUsage, group, usageLine } from "./turns";
  import { t, tk } from "../i18n/index.svelte";

  let { id }: { id: string } = $props();

  // 읽기만 폴더(이슈 140): 패널이 접혀 있어도 입력창 위에 늘 알린다. 지침 창을 닫으면 다시 본다
  let locked = $state(false);
  $effect(() => {
    if (ui.guiding) return;
    const at = id;
    api.folderGuide(at)
      .then((v) => at === id && (locked = !!v.guide.readonly))
      .catch(() => (locked = false));
  });
  let conv = $state<Conversation | null>(null);
  let missing = $state(false);
  let thread: HTMLDivElement | undefined = $state();
  let reverting = $state(false);
  /** 앞선 변경 시점으로 되돌릴 요약 자리(이슈 210) */
  let revertingTo = $state<number | null>(null);
  let viewingChanges = $state(false);
  let width = $state(1280);
  let composer: Composer | undefined = $state();
  let stick = true;
  /** 검색에서 찾아 온 내 요청 자리(잠깐 테두리) */
  let flash = $state<number | null>(null);
  /** 고치는 중인 내 요청 자리와 글 */
  let editing = $state<number | null>(null);
  let editText = $state("");
  /** 뒤에 바뀐 파일이 있어 되돌릴지 묻는 중인 다시 보내기 */
  let pending = $state<{ index: number; text: string; files: string[]; hides: boolean; changes: number; changed: string[] } | null>(null);
  /** 그 자리에 지금 있는 요청 글(엔진이 맞는지 다시 본다) */
  const bodyAt = (index: number) => conv?.messages.find((m) => m.index === index)?.body ?? "";

  const tick = $derived(ui.ticks[id] ?? 0);
  const turns = $derived(conv ? group(conv.messages) : []);
  const used = $derived(conv ? chatUsage(conv.messages) : null);
  // '변경 되돌리기'는 마지막 변경을 되돌리므로 그 변경의 요약 카드에만 붙인다(엔진이 자리를 알려 줌, #211 리뷰).
  // 자리를 주지 않는 예전 자료면 마지막 요약 카드. 앞 카드는 '이 변경 전으로 되돌리기'(이슈 210)
  const revertAt = $derived(
    conv?.last_card !== undefined ? conv.last_card : (conv?.messages.findLast((m) => m.kind === "summary")?.index ?? null),
  );
  const busy = $derived(!!conv?.live);
  /** 마지막 내 요청 자리: 그 요청의 고치기·다시 보내기는 늘 보이고, 앞 요청들은 말풍선에 올렸을 때만 보인다 */
  const lastMine = $derived(conv ? (conv.messages.findLast((m) => m.kind === "mine")?.index ?? -1) : -1);
  const showFiles = $derived(ui.panelShown(width));

  // 미리보기 창에서 고른 곳을 이 대화 입력칸에 넣는다(이슈 141)
  $effect(() => {
    const p = ui.picked;
    if (!p || p.id !== id || !composer) return;
    ui.picked = null;
    // 여러 곳을 고르면 첫 줄(머리말)은 한 번만 둔다(사용자 리뷰)
    const [head, ...rest] = p.text.split("\n");
    composer.fill(composer.typed().includes(head) ? rest.join("\n") : p.text);
  });

  // 검색에서 연 대화(#120 P1-7): 맞은 글이 든 차례의 내 요청으로 스크롤하고 잠깐 표시한다.
  // 이미 열려 있던 대화여도 찾아갈 자리가 바뀌면 다시 움직인다
  $effect(() => {
    const f = ui.focus;
    if (!f || f.id !== id || !conv) return;
    ui.focus = null;
    stick = false;
    const at = conv.messages.findLast((m) => m.kind === "mine" && m.index <= f.index)?.index ?? f.index;
    setTimeout(() => {
      const el = thread?.querySelector<HTMLElement>(`[data-index="${at}"]`);
      if (!el) return;
      el.scrollIntoView?.({ block: "center" });
      flash = at;
      setTimeout(() => (flash = null), 1600);
    });
  });

  async function load() {
    try {
      const c = await api.conversation(id);
      stick = !thread || thread.scrollHeight - thread.scrollTop - thread.clientHeight < 80;
      conv = c;
      missing = false;
      if (stick && ui.focus?.id !== id) queueMicrotask(() => thread && (thread.scrollTop = thread.scrollHeight));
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

  /** 나눈 계획의 일마다 따로 된 작업 공간에 맡긴다(이슈 145): 입력창에서 고른 AI 로 */
  async function split(at: number, parts: { title: string; task: string }[]) {
    const meta = composer?.current();
    if (!meta) return false;
    try {
      const ids = await api.workspaceSplit({ id, at, parts, service: meta.service, model: meta.model, model_label: meta.label, effort: meta.effort });
      await ui.refresh();
      ui.say(t("{n}개로 나눠 맡겼어요. 줄마다 진행을 계획 카드에서 볼 수 있어요.", { n: ids.length }));
      return true;
    } catch (e) {
      ui.say(errText(e), true);
      return false;
    }
  }

  // 대화 하나에서 여러 폴더(이슈 178): 붙인 폴더와 폴더마다 맡기기
  let linked = $state<Linked[]>([]);
  let linkedFor = "";
  $effect(() => {
    if (id === linkedFor) return;
    linkedFor = id;
    linked = [];
    api.foldersGet(id).then((l) => { if (linkedFor === id) linked = l ?? []; }).catch(() => {});
  });

  async function addFolder() {
    const f = await api.pickFolder().catch(() => null);
    if (!f) return;
    try {
      linked = await api.foldersAdd(id, f);
      ui.say(t("폴더를 함께 쓰게 했어요. 다른 폴더의 일을 말하면 AI 가 폴더마다 나눠 맡길 계획을 보여 줘요."));
    } catch (e) {
      ui.say(errText(e), true);
    }
  }

  async function removeFolder(l: Linked) {
    try {
      linked = await api.foldersRemove(id, l.path);
    } catch (e) {
      ui.say(errText(e), true);
    }
  }

  async function route(at: number, parts: { title: string; task: string }[]) {
    const meta = composer?.current();
    if (!meta) return false;
    try {
      const ids = await api.routeSend({ id, at, parts: parts.map((p) => ({ folder: p.title, task: p.task })), service: meta.service, model: meta.model, model_label: meta.label, effort: meta.effort });
      await ui.refresh();
      ui.say(t("폴더 {n}곳에 맡겼어요. 진행은 계획 카드에서 볼 수 있어요.", { n: ids.length }));
      return true;
    } catch (e) {
      ui.say(errText(e), true);
      return false;
    }
  }

  // 대신 조작 중(이슈 148 웹사이트, 256 컴퓨터 앱): 지금 일하는 단계의 마지막 내역이 조작 연결이면 띠로 알리고 멈출 수 있게.
  // 앱은 누르기·입력·키일 때만 '마우스를 쓰지 마세요' 경고, 살펴보기만 할 때는 짧은 안내
  const operating = $derived.by((): "browser" | "desktop" | "desktop-look" | null => {
    const l = conv?.live;
    if (!l || l.status !== "running") return null;
    const last = l.activities[l.activities.length - 1];
    if (!last || last.kind !== "연결") return null; // i18n-ok: 엔진이 보내는 작업 종류와 비교
    if (last.detail.startsWith("browser ")) return "browser";
    if (/^desktop desktop_(press|type|key)\b/.test(last.detail)) return "desktop";
    if (last.detail.startsWith("desktop ")) return "desktop-look";
    return null;
  });

  async function send(text: string, files: string[], meta: { service: ServiceId; model: string | null; label: string; effort: string; research?: boolean }) {
    // 새 요청을 보내면 한도 예약은 지운다. 남겨 두면 나중에 옛 요청이 다시 가며 지금 대화를 앞 판으로 밀어낸다
    ui.cancelResume(id, true);
    try {
      const how = await api.send({ id, text, service: meta.service, model: meta.model, model_label: meta.label, effort: meta.effort, files, research: meta.research || undefined });
      if (how === "now") stick = true;
      return true;
    } catch (e) {
      ui.say(errText(e), true);
      return false;
    }
  }

  // 보기 단추(#120 P1-3): 고른 말을 입력창의 서비스·모델로 그대로 보낸다. 입력창 초안·첨부는 둔다
  let choosing = $state(false);
  // 오른쪽 패널의 'AI 에게 맡기기'(이슈 154): 이 대화 입력창에 글을 넣는다
  $effect(() => {
    const f = ui.filling;
    if (f && f.id === id && composer) {
      ui.filling = null;
      composer.fill(f.text);
    }
  });

  // 이 부분으로 묻기(이슈 135): AI 답에서 글을 고르면 그 옆에 단추를 띄워 인용으로 입력창에 넣는다
  let quote = $state<{ text: string; x: number; y: number } | null>(null);
  function selected() {
    const sel = window.getSelection();
    const picked = sel?.toString().trim() ?? "";
    const node = sel?.anchorNode;
    const el = node instanceof Element ? node : node?.parentElement;
    if (!sel || sel.isCollapsed || !picked || !el?.closest(".ai") || !thread) {
      quote = null;
      return;
    }
    const r = sel.getRangeAt(0).getBoundingClientRect?.() ?? { left: 0, bottom: 0 };
    const box = thread.getBoundingClientRect();
    quote = { text: picked.slice(0, 2000), x: Math.max(8, r.left - box.left), y: r.bottom - box.top + thread.scrollTop + 6 };
  }
  function askQuote() {
    if (!quote || !composer) return;
    const lines = quote.text.split("\n").map((l) => `> ${l}`).join("\n");
    composer.fill(`${lines}\n`);
    quote = null;
    window.getSelection()?.removeAllRanges();
  }

  // 다른 대화로 옮기면 읽던 답을 멈춘다(이슈 134)
  $effect(() => () => speaker.stop());

  // 요약하고 이어가기(이슈 131): 엔진이 정한 요약 요청을 읽기만으로 보내고, 그 요약부터 맥락으로 쓴다
  async function summarize() {
    const meta = composer?.current();
    if (!meta || busy || choosing) return;
    choosing = true;
    try {
      ui.cancelResume(id, true);
      const how = await api.send({ id, text: "", service: meta.service, model: meta.model, model_label: meta.label, effort: meta.effort, files: [], summary: true });
      if (how === "now") stick = true;
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      choosing = false;
    }
  }

  async function choose(text: string) {
    const meta = composer?.current();
    if (!meta || busy || choosing) return; // 두 번 빨리 눌러도 한 번만 보낸다
    choosing = true;
    try {
      await send(text, [], meta);
    } finally {
      choosing = false;
    }
  }

  // 다시 보내기·고쳐 보내기(#129): 그 요청과 뒤 기록은 이전 판으로 남는다.
  // 뒤 대화가 숨겨지거나 뒤에서 파일을 바꿨으면 먼저 알리고 묻는다(되돌리기는 가장 최근 변경만 됨)
  function resend(index: number, text: string, files: string[]) {
    if (busy || !conv) return;
    const after = conv.messages.filter((m) => m.index > index);
    const sums = after.filter((m) => m.kind === "summary");
    const hides = after.some((m) => m.kind === "mine");
    if (hides || sums.length) {
      const changed = (sums.at(-1)?.files ?? []).map((f) => f.name);
      pending = { index, text, files, hides, changes: sums.length, changed };
    } else void go(index, text, files, false);
  }

  async function go(index: number, text: string, files: string[], revertFirst: boolean) {
    const meta = composer?.current();
    if (!meta) return false;
    ui.cancelResume(id, true);
    try {
      if (revertFirst) ui.say(await api.revert(id, null));
      await api.send({ id, text, service: meta.service, model: meta.model, model_label: meta.label, effort: meta.effort, files, rewind: index, rewind_body: bodyAt(index) });
      stick = true;
      editing = null;
      if (!revertFirst) ui.say(t("앞 답은 요청 아래 ‹ › 로 다시 볼 수 있어요."));
      return true;
    } catch (e) {
      ui.say(errText(e), true);
      return false;
    }
  }

  function pick(choice: "revert" | "keep" | null) {
    const p = pending;
    pending = null;
    if (p && choice) void go(p.index, p.text, p.files, choice === "revert");
  }

  function startEdit(index: number, body: string) {
    editing = index;
    editText = body;
  }

  function editKey(e: KeyboardEvent, index: number, files: string[]) {
    if (e.key === "Escape") editing = null;
    // 입력창과 같게 Enter 로 보내고 Shift+Enter 는 줄바꿈, 한글 조합 중에는 무시(#95)
    if (e.key === "Enter" && !e.shiftKey && !e.isComposing && e.keyCode !== 229) {
      e.preventDefault();
      if (editText.trim()) resend(index, editText.trim(), files);
    }
  }

  async function switchTo(index: number, k: number) {
    // 판을 바꾸면 자리가 달라지므로 한도 예약은 지운다(엉뚱한 요청을 다시 보내지 않게)
    ui.cancelResume(id, true);
    try {
      await api.switchVersion(id, index, k);
    } catch (e) {
      ui.say(errText(e), true);
    }
  }

  // 빈 대화의 예시 요청(이슈 172): 누르면 입력창에 들어가고, 고쳐서 보낸다
  const EXAMPLES = [
    // 빈 폴더에서도 말이 되는 것만(사용자 리뷰): 다듬기는 글을 붙여 넣게 끝에 줄을 비운다
    { kind: tk("묻기"), text: tk("이 폴더로 무엇을 할 수 있는지 알려 줘") },
    { kind: tk("만들기"), text: tk("가게 소개 페이지를 만들어 줘. 영업시간과 대표 메뉴를 넣어 줘") },
    { kind: tk("다듬기"), text: tk("아래 글을 읽기 쉬운 말로 다듬어 줘:\n") },
  ];

  async function chooseFolder() {
    const f = await api.pickFolder().catch(() => null);
    if (f) ui.startIn(f);
  }
</script>

<svelte:window bind:innerWidth={width} />

{#if missing}
  <div class="gone"><p>{t("이 대화를 찾지 못했어요. 목록에서 지워졌을 수 있어요.")}</p></div>
{:else if conv}
  <div class="body">
    <div class="center">
      {#if !conv.folder_ok}
        <div class="warn" role="alert">
          {t("폴더를 찾지 못했어요. 옮겼거나 지웠다면 폴더를 다시 골라 새 대화를 시작해 주세요.")}
          <button class="link" type="button" onclick={chooseFolder}>{t("폴더 고르기")}</button>
        </div>
      {/if}
      {#if conv.workspace}
        <!-- 따로 된 작업 공간(이슈 144): 원래 폴더가 아니라는 것과 넣는 길을 늘 보이게 -->
        <div class="space" role="note">
          <span>{t("따로 된 작업 공간이에요({label}). 여기서 바뀐 것은 원래 폴더 '{origin}'에 아직 들어가지 않았어요.", { label: conv.workspace.label, origin: conv.workspace.origin_name })}</span>
          <button class="link" type="button" onclick={() => (ui.merging = { id })}>{t("원래 폴더에 넣기")}</button>
        </div>
      {/if}
      {#if linked.length}
        <!-- 함께 쓰는 폴더(이슈 178): 지금 어느 폴더들이 연결돼 있는지 늘 보이게 -->
        <div class="linked" role="group" aria-label={t("함께 쓰는 폴더")}>
          <span class="lab">{t("함께 쓰는 폴더")}</span>
          {#each linked as l (l.path)}
            <span class="chip" title={l.path}>{l.name}<button type="button" aria-label={t("{name} 폴더 떼기", { name: l.name })} title={t("떼기(폴더 안 파일은 그대로)")} onclick={() => removeFolder(l)}>×</button></span>
          {/each}
          <button class="link" type="button" onclick={addFolder}>{t("＋ 폴더 더하기")}</button>
        </div>
      {/if}
      {#if operating}
        <div class="space browsing" role="status">
          <span>{operating === "desktop"
            ? t("AI 가 허락한 앱을 조작하는 중이에요. 그동안 마우스·키보드를 쓰시면 엉뚱한 곳이 눌릴 수 있어요.")
            : operating === "desktop-look"
              ? t("AI 가 허락한 앱의 창을 살펴보는 중이에요.")
              : t("AI 가 허락한 사이트에서 브라우저를 조작하는 중이에요.")}</span>
          <button class="link" type="button" onclick={() => api.stop(id)}>{t("멈추기")}</button>
        </div>
      {/if}
      {#if ui.lanLinks[id]}
        <!-- 같은 와이파이로 보여 주는 중(이슈 142): 켜 둔 것을 잊지 않게 늘 보이고 바로 끌 수 있게 -->
        <div class="space" role="status">
          <span>{t("같은 와이파이에 이 폴더를 보여 주는 중이에요.")}</span>
          <button class="link" type="button" onclick={() => (ui.lanning = id)}>{t("링크 보기")}</button>
          <button class="link" type="button" onclick={() => api.lanStop(id).then(() => { const n = { ...ui.lanLinks }; delete n[id]; ui.lanLinks = n; }).catch((e) => ui.say(errText(e), true))}>{t("끄기")}</button>
        </div>
      {/if}
      {#if conv.secret}
        <!-- 기록을 남기지 않는 대화(이슈 136): 무엇이 다른지 늘 보이게 -->
        <div class="secret" role="note">{t("기록을 남기지 않는 대화예요. 기억에도 쓰지 않고, 탭을 닫거나 앱을 끄면 사라져요.")}</div>
      {/if}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="thread" bind:this={thread} onmouseup={selected} onkeyup={selected} onscroll={() => (quote = null)}>
        {#if quote}
          <button class="quote" type="button" style="left:{quote.x}px; top:{quote.y}px"
            onmousedown={(e) => e.preventDefault()} onclick={askQuote}>{t("이 부분으로 묻기")}</button>
        {/if}
        {#if !conv.messages.length && !conv.live}
          <div class="hello">
            <h2>{t("'{folder}' 폴더에서 무엇을 할까요?", { folder: conv.folder_name })}</h2>
            <p>{ui.prefs.confirm === "trust"
              ? t("질문엔 바로 답하고, 파일도 바로 바꿔요. '변경 되돌리기'로 돌릴 수 있어요.")
              : t("질문엔 바로 답하고, 파일을 바꿀 땐 계획을 먼저 보여 드려요.")}</p>
            <p class="exhint" id="ex-hint">{t("예시를 누르면 입력창에 들어가요. 고쳐서 보내도, 그대로 보내도 돼요.")}</p>
            <div class="examples" role="group" aria-label={t("예시 요청")}>
              {#each EXAMPLES as ex}
                <button class="ex" type="button" aria-describedby="ex-hint" onclick={() => composer?.fill(t(ex.text))}><b>{t(ex.kind)}</b><span>{t(ex.text).trim()}</span></button>
              {/each}
            </div>
          </div>
        {/if}
        {#each turns as tn, i}
          {#if tn.mine}
            {@const m = tn.mine}
            {@const paths = m.files.map((f) => f.path)}
            <div class="mine" class:lastm={m.index === lastMine} class:flash={flash === m.index} data-index={m.index}>
              {#if editing === m.index}
                <!-- svelte-ignore a11y_autofocus -->
                <textarea class="edit" aria-label={t("고칠 요청")} bind:value={editText} autofocus rows="3"
                  onkeydown={(e) => editKey(e, m.index, paths)}></textarea>
                {#if m.files.length}<p class="ehint">{t("첨부는 그대로 보내요.")}</p>{/if}
                <div class="macts">
                  <button class="btn" type="button" onclick={() => (editing = null)}>{t("취소")}</button>
                  <button class="btn primary" type="button" disabled={!editText.trim() || busy}
                    onclick={() => resend(m.index, editText.trim(), paths)}>{t("고쳐 보내기")}</button>
                </div>
              {:else}
                <div class="b">{m.body}</div>
              {/if}
              {#if m.files.length}
                {@const unread = m.files.filter((f) => f.read === false && !f.unreadable)}
                <div class="thumbs">
                  {#each m.files as f, k}
                    {@const tag = f.unreadable ? t("못 읽는 형식") : f.read === undefined ? "" : f.read ? t("읽음") : t("안 읽음")}
                    <div class="att">
                      <Thumb {id} file={f} size={88} describedby={tag ? `rd-${m.index}-${k}` : undefined} />
                      {#if tag}<span id="rd-{m.index}-{k}" class="read" class:no={f.read === false} class:bad={f.unreadable}>{tag}</span>{/if}
                    </div>
                  {/each}
                </div>
                {#if m.files.some((f) => f.unreadable)}
                  <p class="ehint rhint">{t("AI 가 못 읽는 형식이 있어요. PDF 나 docx 로 저장해 다시 첨부해 주세요.")}</p>
                {/if}
                {#if unread.length}
                  <p class="ehint rhint">{t("안 읽은 첨부가 있어요. 그 파일도 보고 답하게 하려면 '{name}도 읽어 줘'라고 보내 주세요.", { name: unread[0].name })}</p>
                {/if}
              {/if}
              {#if editing !== m.index}
                <div class="macts small">
                  {#if m.versions > 1}
                    <span class="ver" title={t("판을 바꿔도 폴더 파일은 그대로예요.")}>
                      <button type="button" class="arrow" aria-label={t("앞 답 보기")} disabled={busy || m.at === 0}
                        onclick={() => switchTo(m.index, m.at - 1)}>‹</button>
                      <span aria-label={t("보낸 답 {n}개 중 {k}번째", { n: m.versions, k: m.at + 1 })}>{m.at + 1}/{m.versions}</span>
                      <button type="button" class="arrow" aria-label={t("다음 답 보기")} disabled={busy || m.at === m.versions - 1}
                        onclick={() => switchTo(m.index, m.at + 1)}>›</button>
                    </span>
                  {/if}
                  {#if !busy}
                    <button class="link" type="button" title={t("이 요청을 고쳐서 다시 보내요. 지금 답은 ‹ › 로 다시 볼 수 있어요.")}
                      onclick={() => startEdit(m.index, m.body)}>{t("고치기")}</button>
                    <button class="link" type="button" title={t("같은 요청을 다시 보내 새 답을 받아요. 지금 답은 ‹ › 로 다시 볼 수 있어요.")}
                      onclick={() => resend(m.index, m.body, paths)}>{t("다시 보내기")}</button>
                  {/if}
                </div>
                {#if m.versions > 1 && m.at < m.versions - 1}
                  <p class="ehint">{t("앞 답을 보고 있어요. 폴더 파일은 가장 최근 상태 그대로예요.")}</p>
                {/if}
              {/if}
            </div>
          {/if}
          <AiTurn {id} turn={tn.ai} live={i === turns.length - 1 ? conv.live : null} last={i === turns.length - 1}
            canRevert={conv.can_revert && !busy} {revertAt} folderName={conv.folder_name} onrevert={() => (reverting = true)} onchanges={() => (viewingChanges = true)}
            earlier={busy ? [] : (conv.earlier ?? [])} onrevertto={(msg: number) => (revertingTo = msg)}
            onresend={tn.mine && !busy ? () => tn.mine && resend(tn.mine.index, tn.mine.body, tn.mine.files.map((f) => f.path)) : undefined}
            onlater={tn.mine ? (at: number) => tn.mine && ui.resumeAt(id, at, { index: tn.mine.index, text: tn.mine.body, files: tn.mine.files.map((f) => f.path), body: tn.mine.body }) : undefined}
            onpick={busy || choosing ? undefined : choose}
            onwrite={() => composer?.focus()}
            onfork={busy ? undefined : (upto: number, secret: boolean) => ui.fork(id, upto, secret)}
            onsplit={busy || conv.workspace ? undefined : split}
            onroute={busy || conv.workspace ? undefined : route}
            space={!!conv.workspace}
            service={serviceOf(tn.mine?.meta, ui.prefs.service ?? "Claude Code")} />
        {/each}
        {#if used && !busy}<p class="used" title={t("단계마다 AI 서비스가 알려 준 양을 더했어요. 비용은 서비스가 계산한 추정값이에요.")}>{usageLine(used)}</p>{/if}
      </div>
      {#if locked}
        <div class="locked" role="note">
          <span>{t("이 폴더는 읽기만 해요. AI 가 답만 하고 파일은 바꾸지 않아요.")}</span>
          <button class="link" type="button" onclick={() => (ui.guiding = id)}>{t("폴더 지침")}</button>
        </div>
      {/if}
      {#if (conv.length ?? 0) > 0 && !busy}
        <div class="long" class:over={conv.length === 2} role="note">
          <span>{conv.length === 2
            ? t("대화가 길어서 AI 가 앞부분을 못 보고 있어요. 요약하고 이어가면 지금까지 정한 것을 놓치지 않아요.")
            : t("대화가 길어지고 있어요. 더 길어지면 AI 가 앞부분을 못 봐요.")}</span>
          <button class="btn" type="button" disabled={choosing} title={t("지금까지 대화를 요약받고, 그 요약부터 이어서 일해요. 파일은 바꾸지 않아요.")}
            onclick={summarize}>{t("요약하고 이어가기")}</button>
        </div>
      {/if}
      {#if conv.queued?.items.length}<QueueStrip {id} queued={conv.queued} {busy} onedit={(text, f) => composer?.restore(text, f)} />{/if}
      <Composer bind:this={composer} {id} {busy} draft={conv.draft} attaching={conv.attaching} space={!!conv.workspace} queued={conv.queued?.items.length ?? 0}
        onsend={send} onstop={() => api.stop(id)} onfolder={conv.workspace ? undefined : addFolder} />
    </div>
    {#if showFiles}
      <RightPanel {id} marks={conv.marks} {tick} overlay={width < 1100} onclose={() => ui.setPanel(width, false)} />
    {/if}
  </div>
  {#if reverting}<RevertBox {id} onclose={() => (reverting = false)} />{/if}
  {#if revertingTo !== null}<RevertToBox {id} msg={revertingTo} onclose={() => (revertingTo = null)} />{/if}
  {#if viewingChanges}<ChangesBox {id} onclose={() => (viewingChanges = false)} onrevert={() => ((viewingChanges = false), (reverting = true))} />{/if}
  {#if pending}<ResendBox hides={pending.hides} changes={pending.changes} files={pending.changed} canRevert={!!conv.can_revert} onpick={pick} />{/if}
{/if}

<style>
  .body { flex: 1; display: flex; min-height: 0; position: relative; }
  .center { flex: 1; display: flex; flex-direction: column; min-width: 0; }
  .used { margin: 4px 0 0; font-size: var(--fs-tiny); color: var(--text-3); text-align: center; }
  .locked { margin: 0 28px 6px; display: flex; gap: 8px; align-items: baseline; flex-wrap: wrap; font-size: var(--fs-small); color: var(--text-2); }
  .locked .link { background: none; border: 0; padding: 0; color: var(--accent-text); cursor: pointer; text-decoration: underline; font-size: inherit; }
  .warn { margin: 12px 28px 8px; padding: 8px 12px; border: 1px solid var(--danger); border-radius: var(--r-md); color: var(--danger); font-size: var(--fs-small); }
  .link { border: 0; background: none; padding: 0; color: var(--accent-text); cursor: pointer; text-decoration: underline; font-size: var(--fs-small); }
  .thread { position: relative; flex: 1; overflow-y: auto; padding: 20px 28px 16px; display: flex; flex-direction: column; gap: 16px; min-height: 0; }
  .quote { position: absolute; z-index: 4; padding: 5px 10px; border: 1px solid var(--primary); border-radius: var(--r-md); background: var(--primary); color: var(--text-on-primary); font: inherit; font-size: var(--fs-small); cursor: pointer; white-space: nowrap; }
  .quote:hover { background: var(--primary-hover); }
  .hello { margin: auto; max-width: 460px; text-align: center; color: var(--text-2); }
  .hello h2 { margin: 0 0 8px; font-size: var(--fs-window); color: var(--text-1); text-wrap: balance; }
  .hello p { margin: 0; text-wrap: pretty; }
  .mine { align-self: flex-end; max-width: 560px; display: flex; flex-direction: column; align-items: flex-end; gap: 4px; }
  .mine .b {
    background: var(--bubble); border-radius: var(--r-xl) var(--r-xl) var(--r-xs) var(--r-xl); padding: 10px 14px;
    white-space: pre-wrap; overflow-wrap: anywhere;
  }
  .thumbs { display: flex; gap: 6px; flex-wrap: wrap; justify-content: flex-end; }
  .att { display: grid; justify-items: center; gap: 4px; }
  .read { font-size: var(--fs-tiny); color: var(--success-text); }
  .read.no { color: var(--text-2); }
  .read.bad { color: var(--danger-text); }
  .macts { display: flex; gap: 8px; align-items: center; justify-content: flex-end; flex-wrap: wrap; }
  .macts.small { gap: 12px; min-height: 20px; }
  .link { border: 0; background: none; padding: 0; color: var(--text-3); cursor: pointer; font-size: var(--fs-small); }
  .link:hover { color: var(--accent-text); }
  .ver { display: inline-flex; align-items: center; gap: 2px; color: var(--text-3); font-size: var(--fs-small); font-variant-numeric: tabular-nums; }
  .arrow { border: 0; background: none; color: var(--text-2); cursor: pointer; font-size: var(--fs-section); padding: 0 6px; line-height: 1; }
  .mine:not(.lastm) .macts.small .link { opacity: 0; }
  .mine:hover .macts.small .link, .mine:focus-within .macts.small .link { opacity: 1; }
  .arrow:disabled { color: var(--text-3); cursor: default; }
  .ehint { margin: 0; font-size: var(--fs-tiny); color: var(--text-3); text-align: right; word-break: keep-all; }
  /* 첨부 안내는 썸네일 아래 상태 글과 떨어뜨리고(간격 sm), 할 일을 알리니 한 단계 진하게 */
  .rhint { margin-top: 4px; color: var(--text-2); }
  .edit {
    width: min(560px, 70vw); box-sizing: border-box; resize: vertical; font: inherit; color: var(--text-1);
    background: var(--surface); border: 1px solid var(--accent); border-radius: var(--r-lg); padding: 10px 12px;
  }
  .btn { font-weight: 500; font-size: var(--fs-small); color: var(--text-1); background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-md); padding: 6px 12px; cursor: pointer; }
  .btn:hover { background: var(--surface-hover); }
  .btn.primary { background: var(--primary); color: var(--text-on-primary); border-color: var(--primary); }
  .btn:disabled { opacity: .5; cursor: default; }
  .gone { margin: auto; color: var(--text-2); }
  .long { margin: 0 28px 8px; padding: 8px 12px; border: 1px solid var(--border); border-radius: var(--r-md); display: flex; flex-wrap: wrap; gap: 6px 12px; align-items: center; justify-content: space-between; font-size: var(--fs-small); color: var(--text-2); word-break: keep-all; text-wrap: pretty; }
  .long.over { border-color: var(--accent); background: var(--accent-soft); color: var(--accent-text); }
  .long span { flex: 1 1 16em; }
  .space { margin: 10px 16px 0; padding: 8px 12px; border-radius: var(--r-md); background: var(--accent-soft); color: var(--accent-text); font-size: var(--fs-small); word-break: keep-all; text-wrap: pretty; display: flex; gap: 8px; align-items: baseline; flex-wrap: wrap; }
  .space span { flex: 1; min-width: 14em; }
  .linked { margin: 10px 16px 0; display: flex; gap: 6px; align-items: center; flex-wrap: wrap; font-size: var(--fs-small); word-break: keep-all; }
  .linked .lab { color: var(--text-3); }
  .linked .chip { display: inline-flex; gap: 4px; align-items: center; padding: 2px 4px 2px 9px; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--surface); overflow-wrap: anywhere; }
  .linked .chip button { background: none; border: 0; padding: 0 4px; color: var(--text-3); cursor: pointer; font-size: var(--fs-small); }
  .linked .link { background: none; border: 0; padding: 0; color: var(--accent-text); font-size: var(--fs-small); cursor: pointer; }
  .secret { margin: 10px 16px 0; padding: 8px 12px; border-radius: var(--r-md); background: var(--accent-soft); color: var(--accent-text); font-size: var(--fs-small); word-break: keep-all; text-wrap: pretty; }
  .mine.flash .b { outline: 2px solid var(--accent); outline-offset: 2px; transition: outline-color .3s; }
  .examples { display: flex; flex-direction: column; gap: 6px; width: min(520px, 100%); margin: 8px auto 0; }
  .ex { display: flex; gap: 10px; align-items: baseline; text-align: left; padding: 10px 14px; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--surface); color: var(--text-1); font: inherit; cursor: pointer; word-break: keep-all; }
  .ex:hover { background: var(--surface-hover); }
  .ex b { flex: none; min-width: 3.5em; font-size: var(--fs-small); font-weight: 600; color: var(--accent-text); }
  .ex span { text-wrap: pretty; }
  .hello .exhint { margin-top: 16px; font-size: var(--fs-small); color: var(--text-3); }
</style>
