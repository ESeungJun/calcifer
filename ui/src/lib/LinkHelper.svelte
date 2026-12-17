<script lang="ts">
  // 도구 연결 도우미 대화의 '연결 칸'(이슈 348). 입력창 바로 위에 붙어 있고, AI 는 글로 순서를 알려 주기만 한다.
  // 토큰은 여기로만 받는다: 엔진의 연결 파일에만 저장되고 대화 기록·AI 서비스로 가는 글에는 들어가지 않는다.
  // 저장·확인·로그인이 끝나면 결과(성공·실패 이유, 비밀 값 없음)를 대화로 보내 AI 가 다음 안내를 잇게 한다.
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
    service: () => ServiceId | undefined;
    onreport: (text: string) => Promise<unknown>;
  } = $props();

  let link = $state<LinkView | null | undefined>(undefined); // undefined: 읽는 중, null: 지워짐
  let fills = $state<Record<string, string>>({});
  let working = $state<"" | "save" | "probe" | "login">("");
  let note = $state<{ text: string; bad: boolean } | null>(null);
  let logged = $state(false);

  // 이름만 같은 다른 서버면 공식 안내·토큰 칸을 붙이지 않는다(진짜 토큰을 그 서버에 넣게 되므로, 이슈 338 과 같은 기준)
  const card = $derived(link ? cardOf(link.name, link.summary, link.kind) : undefined);
  const guide = $derived(card?.guide);
  const badKey = $derived.by(() => {
    if (!link || !guide?.check || !guide.bad) return "";
    const v = link.missing.map((m) => fills[`${m.place}/${m.key}`]?.trim()).find((x) => x);
    return v && !guide.check(v) ? t(guide.bad) : "";
  });
  const ready = $derived(!!link && link.missing.every((m) => fills[`${m.place}/${m.key}`]?.trim()));
  // 브라우저 로그인을 맡을 수 있는 AI 도구: 입력창에서 고른 것이 되면 그것, 아니면 되는 첫 도구
  const loginWith = $derived.by(() => {
    const can = ui.services.filter((x) => x.id === "Claude Code" || (x.id === "Codex" && link?.transport !== "sse"));
    return can.find((x) => x.id === service()) ?? can[0];
  });

  async function load() {
    try {
      link = (await api.links()).find((l) => l.name === name) ?? null;
    } catch {
      link = null;
    }
  }
  $effect(() => {
    void name;
    void load();
  });

  async function probe() {
    if (!link) return;
    working = "probe";
    try {
      const out = await api.linkProbe(link.name, false);
      await load();
      if (out.ok) {
        note = { text: t("연결됐어요. 도구 {n}개를 쓸 수 있어요.", { n: out.tools.length }), bad: false };
        await onreport(t("연결 확인 결과: 성공했어요. 도구 {n}개를 쓸 수 있어요.", { n: out.tools.length }));
      } else {
        const why = out.problem || t("연결하지 못했어요.");
        note = { text: why, bad: true };
        await onreport(t("연결 확인 결과: 실패했어요. 이유: {why}", { why }));
      }
    } catch (e) {
      note = { text: errText(e), bad: true };
    } finally {
      working = "";
    }
  }

  async function save(e: Event) {
    e.preventDefault();
    if (!link || !ready || badKey || working) return;
    working = "save";
    note = null;
    try {
      for (const m of link.missing) await api.linkFill(link.name, m.place, m.key, fills[`${m.place}/${m.key}`] ?? "");
      fills = {};
      await load();
    } catch (err) {
      note = { text: errText(err), bad: true };
      working = "";
      return;
    }
    await probe();
  }

  async function login() {
    const sv = loginWith;
    if (!link || !sv || working) return;
    working = "login";
    note = { text: t("브라우저에서 로그인 창이 열려요. 허락하면 여기로 돌아와요."), bad: false };
    try {
      await api.linkLogin(link.name, sv.id);
      logged = true;
      note = { text: t("로그인했어요. 이제 {service} 대화에서 '{name}' 을 써요.", { service: sv.name, name: link.name }), bad: false };
      await onreport(t("연결 확인 결과: 브라우저 로그인에 성공했어요."));
    } catch (e) {
      const why = errText(e);
      note = { text: why, bad: true };
      await onreport(t("연결 확인 결과: 브라우저 로그인에 실패했어요. 이유: {why}", { why }));
    } finally {
      working = "";
    }
  }
</script>

{#if link !== undefined}
<div class="lh" role="group" aria-label={t("연결 칸")}>
  <div class="head">
    <Icon name="key" size={14} />
    <b>{t("{name} 연결", { name: card?.title ?? name })}</b>
    {#if !link}<span class="pill bad">{t("지워진 연결")}</span>
    {:else if link.missing.length}<span class="pill bad">{t("채울 칸 있음")}</span>
    {:else if link.tools.length || logged}<span class="pill ok"><Icon name="check" size={12} />{link.tools.length ? t("도구 {n}개", { n: link.tools.length }) : t("로그인함")}</span>
    {:else}<span class="pill plain">{t("확인 전")}</span>{/if}
  </div>
  {#if !link}
    <p class="sub">{t("이 연결은 지워졌어요. 설정 › 도구 연결에서 다시 '연결하기'를 눌러 주세요.")}</p>
  {:else if link.missing.length && !card}
    <p class="sub">{t("이 이름의 연결이 다른 주소로 이미 있어요. 설정 › 도구 연결의 '연결한 도구'에서 직접 채워 주세요.")}</p>
  {:else if link.missing.length}
    <form class="row" onsubmit={save}>
      {#each link.missing as m (m.place + m.key)}
        <input type={m.path ? "text" : "password"} bind:value={fills[`${m.place}/${m.key}`]} placeholder={m.label} aria-label={m.label} autocomplete="off" />
      {/each}
      <button class="btn primary" type="submit" disabled={!ready || !!badKey || !!working}>{working ? t("확인하는 중") : t("저장하고 확인")}</button>
      {#if guide}<button class="btn" type="button" onclick={() => api.openUrl(guide.url).catch((e) => ui.say(errText(e), true))}><Icon name="globe" />{t(guide.open)}</button>{/if}
    </form>
    {#if badKey}<p class="sub bad" role="alert">{badKey}</p>{/if}
    <p class="sub">{t("여기 넣은 값은 이 컴퓨터에만 저장돼요. AI 에게는 보내지 않으니 대화에는 적지 마세요.")}</p>
  {:else}
    <div class="row">
      {#if link.login && !link.tools.length}
        {#if working === "login"}
          <button class="btn" type="button" onclick={() => api.linkLoginCancel()}>{t("로그인 그만두기")}</button>
        {:else if loginWith}
          <button class="btn primary" type="button" disabled={!!working} onclick={login}>{logged ? t("다시 로그인") : t("브라우저로 로그인")}</button>
        {:else}
          <span class="sub">{t("브라우저 로그인은 Claude Code 나 Codex 가 있어야 해요.")}</span>
        {/if}
      {:else}
        <button class="btn" type="button" disabled={!!working} onclick={probe}><Icon name="refresh" />{working === "probe" ? t("확인하는 중") : t("연결 확인")}</button>
      {/if}
      {#if busy && working}<span class="sub">{t("AI 가 답하는 중이라 결과는 다음 요청으로 보내요.")}</span>{/if}
    </div>
  {/if}
  {#if note}<p class="sub" class:bad={note.bad} role="status">{note.text}</p>{/if}
</div>
{/if}

<style>
  .lh { margin: 0 28px 8px; padding: 10px 12px; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--surface); display: flex; flex-direction: column; gap: 6px; font-size: var(--fs-small); word-break: keep-all; }
  .head { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; color: var(--text-1); }
  .row { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
  .row input { flex: 1 1 14em; min-width: 0; padding: 6px 10px; border: 1px solid var(--border-strong); border-radius: var(--r-md); background: var(--bg); color: var(--text-1); font: inherit; }
  .sub { margin: 0; color: var(--text-3); text-wrap: pretty; }
  .btn { display: inline-flex; align-items: center; gap: 5px; font-weight: 500; font-size: var(--fs-small); color: var(--text-1); background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-md); padding: 6px 12px; cursor: pointer; white-space: nowrap; }
  .btn:hover { background: var(--surface-hover); }
  .btn:disabled { opacity: .5; cursor: default; }
  .btn.primary { background: var(--primary); color: var(--text-on-primary); border-color: var(--primary); }
  .btn.primary:hover { background: var(--primary-hover); }
  .pill { display: inline-flex; align-items: center; gap: 3px; font-size: var(--fs-tiny); font-weight: 600; line-height: 1; padding: 4px 8px; border-radius: 999px; border: 1px solid var(--border); color: var(--text-2); background: var(--bg); white-space: nowrap; }
  .pill.ok { color: var(--success); background: var(--success-soft); border-color: color-mix(in srgb, var(--success) 30%, transparent); }
  .pill.bad { color: var(--danger); background: color-mix(in srgb, var(--danger) 10%, var(--surface)); border-color: color-mix(in srgb, var(--danger) 35%, transparent); }
  .sub.bad { color: var(--danger); }
</style>
