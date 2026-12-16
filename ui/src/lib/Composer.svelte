<script lang="ts">
  // 입력창: Enter 로 보내기(#95, 한글 조합 중에는 무시), Shift+Enter 줄바꿈, 첨부, 서비스·모델·생각할 시간, 중지.
  import ServiceSetup from "./ServiceSetup.svelte";
  import { api, errText, UNREADABLE, type Choice, type Readiness, type ServiceId } from "../app";
  import { ui } from "./store.svelte";
  import Icon from "./Icon.svelte";
  import { ASK_SPLIT } from "./split";
  import { t, tk } from "../i18n/index.svelte";

  let {
    id, busy, draft = "", attaching = [], space = false, onsend, onstop, onfolder, queued = 0,
  }: {
    /** 다른 폴더도 함께 쓰기(이슈 178). 작업 공간 대화에서는 없다 */
    onfolder?: () => void;
    /** 맡겨 둔 요청 수(이슈 259). 입력창이 비었을 때 ↑ 키로 마지막 것을 꺼내 고친다 */
    queued?: number;
    /** space: 따로 된 작업 공간의 대화(이슈 144). 그 안에서는 다시 나누지 않는다 */
    id: string; busy: boolean; draft?: string; attaching?: string[]; space?: boolean;
    onsend: (text: string, files: string[], meta: { service: ServiceId; model: string | null; label: string; effort: string; research?: boolean }) => Promise<boolean>;
    onstop: () => void;
  } = $props();

  let text = $state("");
  let files = $state<string[]>([]);
  let models = $state<Choice[]>([{ label: tk("기본 모델"), value: null }]);
  let ready = $state<Readiness | null>(null);
  let box: HTMLTextAreaElement | undefined = $state();
  let saveTimer: ReturnType<typeof setTimeout> | undefined;
  let lastId = "";
  // '@' 로 폴더 파일 고르기(이슈 135). 파일 목록은 '@' 를 처음 칠 때 한 번 읽는다
  // '/' 로 스킬 부르기(이슈 147): 맨 앞에 '/' 를 치면 켜 둔 스킬 목록. 같은 고르기 창을 쓴다
  let mention = $state<{ start: number; q: string; slash?: boolean } | null>(null);
  let skills = $state<{ name: string; description: string }[] | null>(null);
  let skillsFor = "";
  let folderFiles = $state<string[] | null>(null);
  let filesFor = "";
  let sel = $state(0);
  const matches = $derived(
    mention?.slash
      ? (skills ?? []).map((s) => s.name).filter((n) => n.toLowerCase().includes(mention!.q.toLowerCase())).slice(0, 8)
      : mention && folderFiles
        ? folderFiles.filter((f) => f.toLowerCase().includes(mention!.q.toLowerCase())).slice(0, 8)
        : [],
  );
  const loaded = $derived(mention?.slash ? skills !== null : folderFiles !== null);
  const skillNote = (n: string) => skills?.find((s) => s.name === n)?.description ?? "";

  const service = $derived<ServiceId>(ui.prefs.service ?? "Claude Code");
  // 더한 계정(이슈 252). 고른 계정은 화면 설정에 남고 엔진이 보낼 때 읽는다
  const accounts = $derived(ui.accountsOf(service));
  const account = $derived(ui.accountOf(service));
  const accountName = $derived(accounts.find((a) => a.id === account)?.name ?? null);
  const model = $derived(ui.prefs.model ?? null);
  const effort = $derived(ui.prefs.effort ?? "자동"); // i18n-ok: 엔진에 저장하는 설정 값(화면에는 t 로)
  const tone = $derived(ui.prefs.tone ?? "보통"); // i18n-ok: 엔진에 저장하는 설정 값(화면에는 t 로)

  // 고르기 전에 무엇이 되는지 보여 준다(이슈 133). 고르는 칸에 들어가 있는 동안 아래 한 줄로 보인다
  const EFFORT_HINT: Record<string, string> = {
    자동: tk("AI 가 일에 맞춰 생각할 시간을 정해요."),
    빠르게: tk("짧게 생각하고 바로 답해요. 쉬운 일에 좋아요."),
    균형: tk("알맞게 생각하고 답해요."),
    깊게: tk("오래 생각하고 답해요. 어려운 일에 좋지만 느리고 사용량이 많이 들어요."),
  };
  const TONE_HINT: Record<string, string> = {
    보통: tk("AI 가 평소처럼 답해요."),
    짧게: tk("핵심만 서너 줄로 짧게 답해요."),
    쉽게: tk("처음 배우는 사람에게 말하듯 쉬운 말로 풀어서 답해요."),
  };
  const TONES = Object.keys(TONE_HINT);
  /** 생각할 시간·말투 값(엔진에 그대로 저장)의 화면 이름 */
  const NAMES: Record<string, string> = {
    자동: tk("자동"), 빠르게: tk("빠르게"), 균형: tk("균형"), 깊게: tk("깊게"),
    보통: tk("보통"), 짧게: tk("짧게"), 쉽게: tk("쉽게"),
  };
  const nameOf = (v: string) => t(NAMES[v] ?? v);
  const effortHint = (v: string) => (EFFORT_HINT[v] ? t(EFFORT_HINT[v]) : "");
  const toneHint = (v: string) => (TONE_HINT[v] ? t(TONE_HINT[v]) : "");
  let hinting = $state<"model" | "effort" | "tone" | null>(null);
  const modelHint = $derived(models.find((m) => m.value === model)?.hint ?? "");
  const hint = $derived(
    hinting === "model" ? modelHint : hinting === "effort" ? effortHint(effort) : hinting === "tone" ? toneHint(tone) : "",
  );
  const info = $derived(ui.services.find((s) => s.id === service));

  // 대화를 바꾸면 그 대화의 초안·첨부를 불러온다(F10)
  $effect(() => {
    if (id !== lastId) {
      lastId = id;
      text = draft;
      files = [...attaching];
      queueMicrotask(grow);
    }
  });

  // 어디서나 부르는 단축키(이슈 160): 보이는 대화의 입력창으로 커서를 가져온다
  let quickSeen = ui.quickTick;
  $effect(() => {
    const tick = ui.quickTick;
    if (tick !== quickSeen && id === ui.active) queueMicrotask(() => box?.focus());
    quickSeen = tick;
  });

  // 창으로 돌아오면(브라우저 로그인·터미널 설치 뒤) 다시 확인한다
  $effect(() => {
    const again = () => {
      if (ready === "missing" || ready === "logged_out") api.readiness(service, account).then((r) => (ready = r)).catch(() => {});
    };
    window.addEventListener("focus", again);
    return () => window.removeEventListener("focus", again);
  });

  $effect(() => {
    const s = service;
    const a = account;
    // 빠르게 바꾸면 앞 계정의 늦은 응답이 지금 계정 상태를 덮지 않게, 지금 고른 것과 같을 때만 반영한다
    const same = () => s === service && a === account;
    api.models(s, a).then((m) => { if (same() && Array.isArray(m) && m.length) models = m; }).catch(() => {});
    ready = null;
    api.readiness(s, a).then((r) => { if (same()) ready = r; }).catch(() => { if (same()) ready = "unknown"; });
  });

  /** 로그인을 부탁하는 글. 더한 계정이면 그 계정 이름을 붙인다 */
  const loginAsk = () => (accountName ? t("{service} 의 '{name}' 계정에 먼저 로그인해 주세요.", { service, name: accountName }) : t("{service} 에 먼저 로그인해 주세요.", { service }));

  function grow() {
    if (!box) return;
    box.style.height = "auto";
    box.style.height = `${Math.min(box.scrollHeight, 220)}px`;
  }

  /** 커서 앞이 '@글자' 면 파일 고르기를 연다 */
  function findMention() {
    const at = box?.selectionStart ?? text.length;
    const before = text.slice(0, at);
    const sl = /^\/([^\s/]*)$/.exec(before);
    if (sl) {
      if (mention?.q !== sl[1] || !mention?.slash) sel = 0;
      mention = { start: 0, q: sl[1], slash: true };
      const folder = ui.row(id)?.folder ?? null;
      if (skillsFor !== id) {
        skillsFor = id;
        skills = null;
        api.extList(folder)
          // i18n-ok: 엔진이 보내는 종류 이름과 비교
          .then((x) => (skills = x.items.filter((i) => i.kind === "스킬" && i.on).map((i) => ({ name: i.name, description: i.description }))))
          .catch(() => (skills = []));
      }
      return;
    }
    const m = /(^|\s)@([^\s@]*)$/.exec(before);
    if (!m) {
      mention = null;
      return;
    }
    const start = at - m[2].length - 1;
    if (mention?.q !== m[2]) sel = 0;
    mention = { start, q: m[2] };
    if (filesFor !== id) {
      filesFor = id;
      folderFiles = null;
      api.tree(id)
        .then((nodes) => (folderFiles = nodes.filter((n) => !n.dir).map((n) => n.rel)))
        .catch(() => (folderFiles = []));
    }
  }

  /** 고른 파일을 '@경로 ' 로 넣는다(빈칸이 든 이름은 따옴표로) */
  function pickMention(rel: string) {
    if (!mention || !box) return;
    const at = box.selectionStart ?? text.length;
    const word = mention.slash ? `/${rel} ` : /\s/.test(rel) ? `@"${rel}" ` : `@${rel} `;
    const pos = mention.start + word.length;
    text = text.slice(0, mention.start) + word + text.slice(at);
    mention = null;
    changed();
    queueMicrotask(() => {
      box?.focus();
      box?.setSelectionRange(pos, pos);
    });
  }

  function changed() {
    grow();
    findMention();
    clearTimeout(saveTimer);
    const at = id;
    const v = text;
    saveTimer = setTimeout(() => api.saveDraft(at, v).catch(() => {}), 500);
  }

  /** 지금 입력창 글 */
  export function typed() {
    return text;
  }

  /** 입력창에 글을 넣고 끝에 커서를 둔다(예시 요청, 이슈 172). 보내지는 않는다 */
  export function fill(add: string) {
    // 쓰던 글이 있으면 덮지 않고 아래에 붙인다(사용자 리뷰)
    text = text.trim() ? `${text.trimEnd()}\n${add}` : add;
    changed();
    queueMicrotask(() => {
      box?.focus();
      box?.setSelectionRange(text.length, text.length);
    });
  }

  /** 맡겨 둔 요청을 입력창에 되돌려 고친다(이슈 259). 쓰던 글은 덮지 않고 아래에 붙인다 */
  export function restore(body: string, paths: string[]) {
    fill(body);
    if (paths.length) files = [...new Set([...files, ...paths])].slice(0, 10);
  }

  async function recall() {
    try {
      const got = await api.queueTake(id);
      restore(got.text, got.files);
    } catch (e) {
      ui.say(errText(e), true);
    }
  }

  /** 입력창에 커서를 둔다(확인 상자의 '직접 쓰기', 이슈 260) */
  export function focus() {
    box?.focus();
  }

  /** 지금 고른 AI·모델·생각할 시간(다시 보내기에 씀). 설치·로그인이 안 됐으면 알리고 null */
  export function current(): { service: ServiceId; model: string | null; label: string; effort: string } | null {
    if (ready === "missing" || ready === "logged_out") {
      ui.say(ready === "missing" ? t("{service} 를 먼저 설치해 주세요.", { service }) : loginAsk(), true);
      return null;
    }
    // i18n-ok: 엔진에 저장하는 모델 이름(대화 기록에 남음)
    return { service, model, label: models.find((m) => m.value === model)?.label ?? "기본 모델", effort };
  }

  async function send() {
    const body = text.trim();
    // 일하는 중이면 대기열에 맡긴다(이슈 208): 엔진이 지금 일이 끝나면 보낸다
    if (!body) return;
    // 터미널에서 직접 설치·로그인한 뒤일 수 있어 막기 전에 한 번 더 본다(사용자 리뷰)
    if (ready === "missing" || ready === "logged_out") ready = await api.readiness(service, account).catch(() => ready);
    if (ready === "missing" || ready === "logged_out") {
      ui.say(ready === "missing" ? t("{service} 를 먼저 설치해 주세요.", { service }) : loginAsk(), true);
      return;
    }
    const label = models.find((m) => m.value === model)?.label ?? "기본 모델"; // i18n-ok: 엔진에 저장하는 모델 이름(대화 기록에 남음)
    // 0.5초 뒤 초안 저장이 보낸 뒤에 돌면 보낸 글이 초안으로 되살아난다(사용자 리뷰)
    clearTimeout(saveTimer);
    const ok = await onsend(body, files, { service, model, label, effort, research });
    if (ok) {
      text = "";
      files = [];
      research = false;
      queueMicrotask(grow);
    }
  }

  function key(e: KeyboardEvent) {
    // 파일 고르기가 열려 있으면 화살표·Enter·Tab·Esc 는 고르기에 쓴다(이슈 135)
    if (mention && matches.length && !e.isComposing) {
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        sel = (sel + (e.key === "ArrowDown" ? 1 : -1) + matches.length) % matches.length;
        return;
      }
      if (e.key === "Enter" || e.key === "Tab") {
        e.preventDefault();
        pickMention(matches[Math.min(sel, matches.length - 1)]);
        return;
      }
    }
    if (mention && e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      mention = null;
      return;
    }
    // 입력창이 비었을 때 ↑: 마지막에 맡겨 둔 요청을 꺼내 고친다(이슈 259, 터미널과 같은 손버릇)
    if (e.key === "ArrowUp" && !e.isComposing && queued > 0 && !text.trim()) {
      e.preventDefault();
      recall();
      return;
    }
    // 한글 조합 중 Enter 는 글자를 확정하는 키라 보내지 않는다(isComposing, 옛 웹뷰는 keyCode 229)
    if (e.key !== "Enter" || e.isComposing || e.keyCode === 229) return;
    if (e.shiftKey) return;
    e.preventDefault();
    send();
  }

  // 말로 입력하기(이슈 134): 입력창에 커서를 두고 맥 받아쓰기를 켠다. 받아쓴 글은 OS 가 바로 넣는다
  async function dictate() {
    box?.focus();
    try {
      await api.dictate();
    } catch (e) {
      ui.say(errText(e), true);
    }
  }

  // ＋ 메뉴(이슈 128): 파일 첨부·자세히 조사하기. 조사는 다음 한 번 보낼 때만 켜진다
  let plus = $state(false);
  let research = $state(false);
  function plusKey(e: KeyboardEvent) {
    if (e.key === "Escape") plus = false;
  }

  async function attach() {
    try {
      const picked = await api.pickFiles();
      add(picked);
    } catch (e) {
      ui.say(errText(e), true);
    }
  }

  export function add(paths: string[]) {
    const next = [...files];
    for (const p of paths) if (!next.includes(p)) next.push(p);
    if (next.length > 10) ui.say(t("첨부는 10개까지 할 수 있어요."), true);
    files = next.slice(0, 10);
    api.setAttaching(id, files).catch(() => {});
  }

  function drop(p: string) {
    files = files.filter((f) => f !== p);
    api.setAttaching(id, files).catch(() => {});
  }

  const name = (p: string) => p.split(/[\\/]/).pop() ?? p;
  // AI 가 내용을 못 읽는 형식은 보내기 전에 알려 준다(이슈 139). 보낸 뒤에는 엔진이 사본까지 보고 다시 정한다
  const noRead = (p: string) => UNREADABLE.includes(p.split(".").pop()?.toLowerCase() ?? "");
</script>

{#if ready === "missing" || ready === "logged_out"}
  <div class="notice" role="region" aria-label={t("{service} 준비", { service })}>
    <b>{ready === "missing" ? t("{service} 가 이 컴퓨터에 없어요.", { service }) : accountName ? t("{service} 의 '{name}' 계정에 로그인해 주세요.", { service, name: accountName }) : t("{service} 에 로그인해 주세요.", { service })}</b>
    <ServiceSetup {service} {account} {ready} onready={(r) => (ready = r)} />
  </div>
{/if}

<svelte:window onclick={(e) => { if (plus && !(e.target as Element | null)?.closest?.(".plus")) plus = false; }} />
<div class="composer">
  {#if research}
    <div class="mode" role="note">
      <span><b>{t("자세히 조사하기")}</b> {t("웹에서 여러 출처를 찾아 비교하고, 출처를 단 보고서로 답해요. 파일은 바꾸지 않고 시간이 더 걸려요.")}</span>
      <button class="link" type="button" onclick={() => (research = false)}>{t("끄기")}</button>
    </div>
  {/if}
  {#if files.length}
    <div class="chips">
      {#each files as f (f)}
        <span class="chip" title={noRead(f) ? t("{path}\nAI 가 이 형식은 내용을 못 읽어요. PDF 나 docx 로 저장해 첨부해 주세요.", { path: f }) : f}>
          <span class="nm">{name(f)}</span>
          {#if noRead(f)}<span class="warn">{t("AI 가 못 읽어요")}</span>{/if}
          <button type="button" aria-label={t("{name} 첨부 빼기", { name: name(f) })} onclick={() => drop(f)}>✕</button>
        </span>
      {/each}
    </div>
  {/if}
  {#if mention && matches.length}
    <ul class="mention" role="listbox" aria-label={mention.slash ? t("켜 둔 스킬") : t("이 폴더 파일")}>
      {#each matches as f, i (f)}
        <li role="option" aria-selected={i === sel}>
          <button type="button" class:on={i === sel} onmousedown={(e) => { e.preventDefault(); pickMention(f); }}>
            {#if mention.slash}<b>/{f}</b>{#if skillNote(f)}<span class="note">{skillNote(f)}</span>{/if}{:else}{f}{/if}
          </button>
        </li>
      {/each}
    </ul>
  {:else if mention && loaded && !matches.length}
    <div class="mention empty" role="status">{mention.slash ? t("켜 둔 스킬이 없어요. 설정 › 스킬·에이전트의 '스킬 모음'에서 더할 수 있어요.") : t("맞는 파일이 없어요.")}</div>
  {/if}
  <textarea bind:this={box} bind:value={text} oninput={changed} onkeydown={key} onclick={findMention} onblur={() => (mention = null)} rows="2"
    placeholder={busy
      ? t("다음에 할 일을 적어 두세요. 지금 일이 끝나면 이어서 보내요.\nEnter 로 맡기고, 줄을 바꾸려면 Shift+Enter 를 눌러요.")
      : t("하고 싶은 일을 적어 주세요. 사진이나 파일을 끌어다 놓아도 돼요.\nEnter 로 보내고, 줄을 바꾸려면 Shift+Enter 를 눌러요.")}
    aria-label={t("요청 입력")}></textarea>
  <div class="row2">
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <span class="plus" onkeydown={plusKey}>
      <button class="clip" type="button" title={t("파일 첨부·자세히 조사하기")} aria-label={t("더하기")} aria-haspopup="menu" aria-expanded={plus}
        onclick={() => (plus = !plus)}>＋</button>
      {#if plus}
        <div class="menu" role="menu" aria-label={t("더하기")}>
          <button type="button" role="menuitem" onclick={() => { plus = false; void attach(); }}>
            <b>{t("파일 첨부")}</b><span>{t("사진·문서를 AI 에게 같이 보내요")}</span>
          </button>
          <button type="button" role="menuitem" onclick={() => { plus = false; research = true; box?.focus(); }}>
            <b>{t("자세히 조사하기")}</b><span>{t("웹에서 출처를 모아 보고서로 답해요")}</span>
          </button>
          <button type="button" role="menuitem" onclick={() => { plus = false; ui.scheduling = { id, text: text.trim() }; }}>
            <b>{t("정해진 시간마다 돌리기")}</b><span>{t("매일·평일·매주 같은 요청을 읽기만으로 보내요")}</span>
          </button>
          <button type="button" role="menuitem" onclick={() => { plus = false; ui.importing = { id }; }}>
            <b>{t("쓰던 도구의 대화 가져오기")}</b><span>{t("이 폴더에서 Claude Code·Codex 로 나눈 대화를 가져와요")}</span>
          </button>
          {#if !space}
            <button type="button" role="menuitem" onclick={() => { plus = false; const meta = current(); if (meta) ui.branching = { id, text: text.trim(), meta }; }}>
              <b>{t("여러 안 받기")}</b><span>{t("폴더 사본 여러 개에서 같은 일을 맡기고 비교해요")}</span>
            </button>
            <button type="button" role="menuitem" onclick={() => { plus = false; text = text.trim() ? `${text.trimEnd()}\n\n${ASK_SPLIT}` : ASK_SPLIT; changed(); box?.focus(); }}>
              <b>{t("나눠서 맡기기")}</b><span>{t("큰 일을 AI 가 나누면, 나눈 일마다 다른 AI 에게 동시에 맡겨요")}</span>
            </button>
            {#if onfolder}
              <button type="button" role="menuitem" onclick={() => { plus = false; onfolder?.(); }}>
                <b>{t("다른 폴더도 함께 쓰기")}</b><span>{t("폴더를 더 붙이면 AI 가 폴더마다 알맞은 일을 나눠 맡겨요")}</span>
              </button>
            {/if}
          {/if}
        </div>
      {/if}
    </span>
    <select aria-label={t("AI 서비스")} value={service} onchange={(e) => { ui.setPref("service", e.currentTarget.value as ServiceId); ui.setPref("model", null); }}>
      {#each ui.services as s}<option value={s.id}>{s.name}</option>{/each}
    </select>
    {#if accounts.length}
      <!-- 계정을 더했을 때만(이슈 252). 바꾸면 모델 목록·로그인 상태를 그 계정으로 다시 본다 -->
      <select aria-label={t("계정")} value={account ?? ""} onchange={(e) => ui.pickAccount(service, e.currentTarget.value || null)}>
        <option value="">{t("기본 계정")}</option>
        {#each accounts as a (a.id)}<option value={a.id}>{a.name}</option>{/each}
      </select>
    {/if}
    <select aria-label={t("모델")} aria-describedby={hinting === "model" && hint ? "choice-hint" : undefined} title={modelHint || undefined}
      value={model ?? ""} onfocus={() => (hinting = "model")} onblur={() => (hinting = null)}
      onchange={(e) => ui.setPref("model", e.currentTarget.value || null)}>
      {#each models as m}<option value={m.value ?? ""} title={m.hint ?? undefined}>{t(m.label)}</option>{/each}
    </select>
    <!-- Gemini CLI 는 생각할 시간을 받지 않아 고르게 하지 않는다(이슈 253 코드 리뷰) -->
    {#if service !== "Gemini CLI"}
    <select aria-label={t("생각할 시간")} aria-describedby={hinting === "effort" && hint ? "choice-hint" : undefined} title={effortHint(effort) || undefined}
      value={effort} onfocus={() => (hinting = "effort")} onblur={() => (hinting = null)}
      onchange={(e) => ui.setPref("effort", e.currentTarget.value)}>
      {#each ui.efforts as f}<option value={f} title={effortHint(f) || undefined}>{t("생각: {v}", { v: nameOf(f) })}</option>{/each}
    </select>
    {/if}
    <select aria-label={t("답 말투")} aria-describedby={hinting === "tone" && hint ? "choice-hint" : undefined} title={toneHint(tone) || undefined}
      value={tone} onfocus={() => (hinting = "tone")} onblur={() => (hinting = null)}
      onchange={(e) => ui.setPref("tone", e.currentTarget.value)}>
      {#each TONES as tn}<option value={tn} title={toneHint(tn) || undefined}>{t("말투: {v}", { v: nameOf(tn) })}</option>{/each}
    </select>
    <button class="mic" type="button" title={t("말로 입력하기(맥 받아쓰기). 말한 글이 입력창에 들어가요.")} aria-label={t("말로 입력하기")}
      onmousedown={(e) => e.preventDefault()} onclick={dictate}><Icon name="mic" size={17} /></button>
    {#if busy}
      {#if text.trim()}
        <button class="send later" type="button" title={t("지금 일이 끝나면 보내기 (Enter)")} aria-label={t("끝나면 보내기")} onclick={send}><Icon name="send" size={18} /></button>
      {/if}
      <button class="send stop" class:paired={!!text.trim()} type="button" title={t("중지")} aria-label={t("중지")} onclick={onstop}><Icon name="stop" size={18} filled /></button>
    {:else}
      <button class="send" type="button" title={t("보내기 (Enter)")} aria-label={t("보내기")} disabled={!text.trim()} onclick={send}><Icon name="send" size={18} /></button>
    {/if}
  </div>
</div>
{#if hint}<p class="hint" id="choice-hint">{hint}</p>{/if}
<div class="foot">{t("보낸 내용과 첨부 파일은 고른 AI 서비스로 전달돼요. 대화 기록은 이 기기에만 저장돼요.")}</div>

<style>
  .mention {
    position: absolute; left: 12px; right: 12px; bottom: calc(100% + 4px); z-index: 5; margin: 0; padding: 4px; list-style: none;
    background: var(--surface); border: 1px solid var(--border-strong); border-radius: var(--r-md);
    max-height: 240px; overflow-y: auto;
  }
  .mention.empty { padding: 8px 12px; font-size: var(--fs-small); color: var(--text-2); }
  .mention button {
    display: block; width: 100%; text-align: left; padding: 6px 10px; border: 0; border-radius: var(--r-sm); background: none;
    color: var(--text-1); font: inherit; font-size: var(--fs-small); cursor: pointer; overflow-wrap: anywhere;
  }
  .mention button.on, .mention button:hover { background: var(--surface-hover); }
  .mention .note { display: block; color: var(--text-2); font-size: var(--fs-tiny); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .notice {
    margin: 0 28px 8px; padding: 10px 14px; border: 1px solid var(--accent); border-radius: var(--r-lg);
    background: var(--accent-soft); display: flex; flex-wrap: wrap; gap: 4px 12px; align-items: baseline; font-size: var(--fs-small);
  }
  .notice b { color: var(--accent-text); }
  .composer { position: relative; margin: 0 28px 6px; border: 1px solid var(--border); border-radius: var(--r-xl); padding: 10px 10px 10px 14px; background: var(--surface); }
  .composer:focus-within { border-color: var(--border-strong); }
  textarea {
    width: 100%; min-height: 40px; resize: none; border: 0; outline: none; background: transparent;
    color: var(--text-1); font: inherit; line-height: 1.55; padding: 0;
  }
  textarea::placeholder { color: var(--text-3); }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; margin-bottom: 8px; }
  .chip {
    display: inline-flex; align-items: center; gap: 4px; max-width: 220px; padding: 3px 4px 3px 9px;
    border: 1px solid var(--border); border-radius: var(--r-xl); font-size: var(--fs-small); background: var(--bg);
    white-space: nowrap;
  }
  .chip .nm { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .chip .warn { flex: none; font-size: var(--fs-tiny); color: var(--danger-text); }
  .chip button {
    flex: none; width: 22px; height: 22px; display: grid; place-items: center; border: 0; border-radius: 50%;
    background: none; color: var(--text-3); cursor: pointer; font-size: var(--fs-tiny);
  }
  .chip button:hover { background: var(--surface-hover); color: var(--text-1); }
  .row2 { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
  .clip {
    width: 30px; height: 30px; border-radius: 50%; border: 1px solid var(--border); display: grid; place-items: center;
    color: var(--text-2); background: none; cursor: pointer;
  }
  .clip:hover { background: var(--surface-hover); }
  .mic {
    margin-left: auto; width: 30px; height: 30px; border-radius: 50%; border: 0; display: grid; place-items: center;
    color: var(--text-2); background: none; cursor: pointer;
  }
  .mic:hover { background: var(--surface-hover); color: var(--text-1); }
  .mic + .send { margin-left: 6px; }
  .plus { position: relative; }
  .menu {
    position: absolute; bottom: calc(100% + 6px); left: 0; z-index: 5; min-width: 240px; padding: 4px;
    border: 1px solid var(--border); border-radius: var(--r-md); background: var(--surface); display: flex; flex-direction: column;
  }
  .menu button {
    display: flex; flex-direction: column; align-items: flex-start; gap: 2px; padding: 8px 10px; border: 0; border-radius: var(--r-sm);
    background: none; color: var(--text-1); font: inherit; font-size: var(--fs-small); text-align: left; cursor: pointer; word-break: keep-all;
  }
  .menu button:hover, .menu button:focus-visible { background: var(--surface-hover); }
  .menu span { color: var(--text-2); }
  .mode {
    display: flex; flex-wrap: wrap; gap: 4px 12px; align-items: baseline; justify-content: space-between; margin-bottom: 6px;
    padding: 6px 10px; border-radius: var(--r-md); background: var(--accent-soft); color: var(--accent-text); font-size: var(--fs-small);
    word-break: keep-all; text-wrap: pretty;
  }
  .mode span { flex: 1 1 16em; }
  select {
    font: inherit; font-size: var(--fs-small); color: var(--text-2); padding: 5px 6px; border-radius: var(--r-md);
    border: 1px solid transparent; background: transparent; cursor: pointer; max-width: 160px;
  }
  select:hover { background: var(--surface-hover); }
  .hint { margin: 6px 28px 0; font-size: var(--fs-small); color: var(--text-2); word-break: keep-all; text-wrap: pretty; }
  .send {
    margin-left: auto; width: 34px; height: 34px; border-radius: 50%; border: 0; background: var(--primary);
    color: var(--text-on-primary); display: grid; place-items: center; font-weight: 700; cursor: pointer;
  }
  .send:disabled { background: var(--primary-disabled); cursor: default; }
  /* 일하는 중 맡겨 두기(이슈 208): 보내기는 테두리만, 중지는 그 옆에 */
  .send.later { background: var(--surface); color: var(--text-1); border: 1px solid var(--border-strong); }
  .send.stop.paired { margin-left: 6px; }
  .send :global(.i) { stroke-width: 2.2; }
  .foot { text-align: center; color: var(--text-3); font-size: var(--fs-tiny); padding: 0 12px 10px; text-wrap: balance; }
</style>
