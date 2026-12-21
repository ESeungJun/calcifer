<script lang="ts">
  // 도구 연결 도우미 대화의 '연결 칸'(이슈 348). 입력창 바로 위에 붙어 있고, AI 는 글로 순서를 알려 주기만 한다.
  // 토큰은 여기로만 받는다: 엔진이 그 값으로 먼저 연결을 확인하고 통과했을 때만 연결 파일에 저장한다
  // (틀린 값이 저장되면 칸이 사라져 다시 넣을 길이 없다). 대화 기록·AI 서비스로 가는 글에는 들어가지 않는다.
  // 확인·로그인이 끝나면 결과(성공·실패 이유, 비밀 값 없음)를 대화로 보내 AI 가 다음 안내를 잇게 한다.
  import { api, errText, type LinkView, type ServiceId } from "../app";
  import { t } from "../i18n/index.svelte";
  import Icon from "./Icon.svelte";
  import { cardOf } from "./linkcards";
  import { ui } from "./store.svelte";

  let { name, busy, service, onreport }: {
    name: string;
    /** AI 가 답하는 중이면 결과 보고는 맡겨 둔 요청으로 간다 */
    busy: boolean;
    /** 지금 입력창에서 고른 AI(브라우저 로그인을 그 도구로 한다) */
    service: ServiceId | undefined;
    onreport: (text: string) => Promise<unknown>;
  } = $props();

  // undefined: 읽는 중, null: 지워짐. 읽지 못한 것은 failed 로 따로 둔다(지워졌다고 안내하면 다시 '연결하기'를 누르게 된다)
  let link = $state<LinkView | null | undefined>(undefined);
  let failed = $state(false);
  let fills = $state<Record<string, string>>({});
  let working = $state<"" | "save" | "probe" | "login">("");
  let note = $state<{ text: string; bad: boolean } | null>(null);
  let stopped = false;
  let noteEl = $state<HTMLElement>();

  // 이름만 같은 다른 서버면 공식 안내·토큰 칸·확인 단추를 붙이지 않는다(진짜 토큰을 그 서버에 넣게 되므로, 이슈 338 과 같은 기준)
  const card = $derived(link ? cardOf(link.name, link.summary, link.kind) : undefined);
  const guide = $derived(card?.guide);
  const done = $derived(!!link && (link.tools.length > 0 || !!link.logged));
  const badKey = $derived.by(() => {
    if (!link || !guide?.check || !guide.bad) return "";
    const v = link.missing.map((m) => fills[`${m.place}/${m.key}`]?.trim()).find((x) => x);
    return v && !guide.check(v) ? t(guide.bad) : "";
  });
  const ready = $derived(!!link && link.missing.every((m) => fills[`${m.place}/${m.key}`]?.trim()));
  // 브라우저 로그인을 맡을 수 있는 AI 도구: 입력창에서 고른 것이 되면 그것, 아니면 되는 첫 도구
  const loginWith = $derived.by(() => {
    const can = ui.services.filter((x) => x.id === "Claude Code" || (x.id === "Codex" && link?.transport !== "sse"));
    return can.find((x) => x.id === service) ?? can[0];
  });

  async function load() {
    try {
      link = (await api.links()).find((l) => l.name === name) ?? null;
      failed = false;
    } catch {
      failed = true;
    }
  }
  $effect(() => {
    void name;
    void load();
  });

  // 누른 단추가 사라지는 경우가 있어(저장 뒤 입력 줄이 없어짐) 결과 글로 포커스를 옮긴다
  function tell(text: string, bad: boolean) {
    note = { text, bad };
    queueMicrotask(() => noteEl?.focus());
  }

  async function finish(out: { ok: boolean; tools: unknown[]; problem: string }) {
    await load();
    if (out.ok) {
      tell(t("연결됐어요. 도구 {n}개를 쓸 수 있어요.", { n: out.tools.length }), false);
      await onreport(t("연결 확인 결과: 성공했어요. 도구 {n}개를 쓸 수 있어요.", { n: out.tools.length }));
    } else {
      const why = out.problem || t("연결하지 못했어요.");
      tell(why, true);
      await onreport(t("연결 확인 결과: 실패했어요. 이유: {why}", { why }));
    }
  }

  async function probe() {
    if (!link || !card || working) return;
    working = "probe";
    try {
      await finish(await api.linkProbe(link.name, false));
    } catch (e) {
      tell(errText(e), true);
    } finally {
      working = "";
    }
  }

  async function save(e: Event) {
    e.preventDefault();
    if (!link || !card || !ready || badKey || working) return;
    working = "save";
    note = null;
    try {
      const out = await api.linkFillCheck(link.name, link.summary, link.missing.map((m) => [m.place, m.key, fills[`${m.place}/${m.key}`] ?? ""]));
      // 통과하지 못하면 저장되지 않는다: 넣은 값은 칸에 남겨 고쳐서 다시 누를 수 있게 한다
      if (out.ok) fills = {};
      await finish(out);
    } catch (err) {
      await load();
      tell(errText(err), true);
    } finally {
      working = "";
    }
  }

  async function login() {
    const sv = loginWith;
    if (!link || !card || !sv || working) return;
    working = "login";
    stopped = false;
    note = { text: t("브라우저에 로그인 창이 열려요. 허용한 뒤 이 창으로 돌아와 주세요."), bad: false };
    try {
      await api.linkLogin(link.name, sv.id);
      await load();
      tell(t("{title} 에 로그인했어요. {service} 로 하는 대화에서 쓸 수 있어요.", { title: card.title, service: sv.name }), false);
      await onreport(t("연결 확인 결과: 브라우저 로그인에 성공했어요."));
    } catch (e) {
      tell(errText(e), true);
      // 사용자가 그만둔 것은 AI 에게 보내지 않는다. 실패 이유 원문(CLI 출력)도 보내지 않고 연결 칸에만 보인다
      if (!stopped) await onreport(t("연결 확인 결과: 브라우저 로그인에 실패했어요."));
    } finally {
      working = "";
    }
  }

  function stopLogin() {
    stopped = true;
    void api.linkLoginCancel();
  }
</script>

<div class="lh" class:slim={done} role="group" aria-labelledby="lh-title">
  <div class="head">
    <Icon name="key" size={14} />
    <b id="lh-title">{t("{name} 연결", { name: card?.title ?? name })}</b>
    {#if failed}<span class="pill bad">{t("읽지 못함")}</span>
    {:else if link === undefined}<span class="pill">{t("읽는 중")}</span>
    {:else if !link}<span class="pill">{t("지워진 연결")}</span>
    {:else if done}<span class="pill ok"><Icon name="check" size={12} />{link.tools.length ? t("도구 {n}개", { n: link.tools.length }) : t("로그인함")}</span>
    {:else if note?.bad}<span class="pill bad">{t("연결 안 됨")}</span>
    {:else if link.missing.length}<span class="pill">{t("토큰 입력 전")}</span>
    {:else}<span class="pill">{link.login ? t("로그인 전") : t("연결 확인 전")}</span>{/if}
    {#if done && link && card}
      <span class="end">
        {#if link.tools.length}
          <button class="btn" type="button" disabled={!!working} aria-busy={working === "probe"} onclick={probe}><Icon name="refresh" />{working === "probe" ? t("확인 중") : t("연결 확인")}</button>
        {:else if working === "login"}
          <button class="btn" type="button" onclick={stopLogin}>{t("로그인 취소")}</button>
        {:else if loginWith}
          <button class="btn" type="button" disabled={!!working} onclick={login}>{t("다시 로그인")}</button>
        {/if}
      </span>
    {/if}
  </div>
  {#if failed}
    <div class="row"><span class="sub bad">{t("연결 정보를 읽지 못했어요.")}</span><button class="btn" type="button" onclick={load}><Icon name="refresh" />{t("다시 읽기")}</button></div>
  {:else if link === undefined}
    <!-- 읽는 동안에도 틀은 그려 둔다(읽고 나서 상자가 생기면 대화가 밀린다) -->
  {:else if !link}
    <p class="sub">{t("이 연결은 지워졌어요. 설정 › 도구 연결에서 다시 '연결하기'를 눌러 주세요.")}</p>
  {:else if !card}
    <p class="sub">{t("이 이름의 연결이 다른 주소로 바뀌었어요. 설정 › 도구 연결의 '연결한 도구'에서 직접 확인해 주세요.")}</p>
  {:else if link.missing.length}
    <form class="row" onsubmit={save}>
      {#each link.missing as m (m.place + m.key)}
        <input type={m.path ? "text" : "password"} bind:value={fills[`${m.place}/${m.key}`]} placeholder={t("복사한 {label} 붙여 넣기", { label: m.label })} aria-label={m.label} aria-invalid={!!badKey} aria-describedby={badKey ? "lh-bad" : undefined} autocomplete="off" />
      {/each}
      <button class="btn primary" type="submit" disabled={!ready || !!badKey || !!working} aria-busy={working === "save"}>{working ? t("확인 중") : t("저장하고 확인")}</button>
      {#if guide}<button class="btn" type="button" onclick={() => api.openUrl(guide.url).catch((e) => ui.say(errText(e), true))}><Icon name="globe" />{t(guide.open)}</button>{/if}
    </form>
    {#if badKey}<p class="sub bad" id="lh-bad">{badKey}</p>{/if}
    <p class="sub strong">{t("토큰은 이 칸에만 넣어 주세요. 이 컴퓨터에만 저장되고 AI 에게는 보내지 않아요. 확인 결과만 대화로 보내 AI 가 이어서 알려 줘요.")}</p>
  {:else if !done}
    <div class="row">
      {#if link.login}
        {#if working === "login"}
          <button class="btn" type="button" onclick={stopLogin}>{t("로그인 취소")}</button>
        {:else if loginWith}
          <button class="btn primary" type="button" disabled={!!working} onclick={login}>{t("브라우저로 로그인")}</button>
        {:else}
          <span class="sub">{t("브라우저 로그인은 Claude Code 나 Codex 가 있어야 해요.")}</span>
        {/if}
      {:else}
        <button class="btn" type="button" disabled={!!working} aria-busy={working === "probe"} onclick={probe}><Icon name="refresh" />{working === "probe" ? t("확인 중") : t("연결 확인")}</button>
      {/if}
    </div>
  {/if}
  {#if busy && working}<p class="sub">{t("AI 가 답을 마치면 결과를 이어서 보내요.")}</p>{/if}
  <!-- 화면 읽기 프로그램이 읽도록 자리는 늘 둔다 -->
  <p class="sub note" class:bad={note?.bad} class:empty={!note} bind:this={noteEl} tabindex="-1" role={note?.bad ? "alert" : "status"}>{note?.text ?? ""}</p>
</div>

<style>
  .lh { margin: 0 var(--gutter, 28px) 8px; padding: 12px; border: 1px solid var(--border); border-radius: var(--r-lg); background: var(--surface); display: flex; flex-direction: column; gap: 6px; font-size: var(--fs-small); word-break: keep-all; }
  .lh.slim { padding: 8px 12px; }
  .head { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; color: var(--text-1); }
  .head b { min-width: 0; overflow-wrap: anywhere; }
  .end { margin-left: auto; display: inline-flex; gap: 8px; }
  .row { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
  .row input { flex: 1 1 14em; min-width: 0; padding: 6px 10px; border: 1px solid var(--border-strong); border-radius: var(--r-md); background: var(--bg); color: var(--text-1); font: inherit; }
  .row input::placeholder { color: var(--text-3); }
  .row input[aria-invalid="true"] { border-color: var(--danger); }
  /* 실패 이유에 주소·경로가 들어오면 넘칠 때만 끊는다 */
  .sub { margin: 0; color: var(--text-3); text-wrap: pretty; overflow-wrap: anywhere; }
  .sub.strong { color: var(--text-2); }
  .sub.bad { color: var(--danger); }
  .note.empty { display: none; }
  .note:focus { outline: none; }
  .btn { display: inline-flex; align-items: center; gap: 6px; font-weight: 500; font-size: var(--fs-small); color: var(--text-1); background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-md); padding: 6px 12px; cursor: pointer; white-space: nowrap; }
  .btn:hover { background: var(--surface-hover); }
  .btn:disabled { opacity: .5; cursor: default; }
  .btn.primary { background: var(--primary); color: var(--text-on-primary); border-color: var(--primary); min-width: 8em; justify-content: center; }
  .btn.primary:hover { background: var(--primary-hover); }
  .btn.primary:disabled { opacity: 1; background: var(--primary-disabled); border-color: var(--primary-disabled); }
  .pill { display: inline-flex; align-items: center; gap: 3px; font-size: var(--fs-tiny); font-weight: 600; line-height: 1; padding: 4px 8px; border-radius: 999px; border: 1px solid var(--border); color: var(--text-2); background: var(--bg); white-space: nowrap; }
  /* 작은 글자는 대비가 맞는 글자·바탕 짝 토큰을 쓴다 */
  .pill.ok { color: var(--success-text); background: var(--success-soft); border-color: transparent; }
  .pill.bad { color: var(--danger-text); background: var(--danger-soft); border-color: transparent; }
</style>
