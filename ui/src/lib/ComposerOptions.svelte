<script lang="ts">
  // 입력창 아래 줄의 요청 설정(이슈 290): 단추 하나에 지금 고른 것을 보이고, 누르면 위로 팝업이 떠서
  // AI 서비스·계정(이슈 252)·모델·생각할 시간·답 말투를 한 장에서 보고 바로 바꾼다.
  // 칸마다 실제 라디오 단추라 Tab 으로 칸을 옮기고 화살표로 고른다. Esc·바깥 누르기로 닫으면 단추로 돌아온다.
  import { outside, popSide, type Side } from "./popside";
  import { svcKind, type Account, type Choice, type ServiceId } from "../app";
  import { ui } from "./store.svelte";
  import ServiceIcon from "./ServiceIcon.svelte";
  import { t, tk } from "../i18n/index.svelte";

  let {
    service, accounts, account, models, model, effort, tone, own = false, onadopt,
  }: {
    service: ServiceId; accounts: Account[]; account: string | null;
    models: Choice[]; model: string | null; effort: string; tone: string;
    /** 보이는 AI 가 이 대화에서만 쓰는 것인지(이슈 481). 직접 고르면 앱 전체 선택이 된다 */
    own?: boolean; onadopt?: () => void;
  } = $props();

  // 고르기 전에 무엇이 되는지 보여 준다(이슈 133)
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
  const hintOf = (map: Record<string, string>, v: string) => (map[v] ? t(map[v]) : "");

  const accountName = $derived(accounts.find((a) => a.id === account)?.name ?? null);
  const modelLabel = $derived(t(models.find((m) => m.value === model)?.label ?? tk("기본 모델")));
  // Gemini CLI 는 생각할 시간을 받지 않아 고르게 하지 않는다(이슈 253 코드 리뷰)
  const hasEffort = $derived(service !== "Gemini CLI");

  // 입력창이 여러 개 떠도 라디오 묶음이 섞이지 않게 입력창마다 이름을 따로 붙인다
  const uid = $props.id();
  let open = $state(false);
  let side = $state<Side>({ down: false, max: 520 });
  let trigger: HTMLButtonElement | undefined = $state();
  let panel: HTMLDivElement | undefined = $state();

  async function show() {
    side = popSide(trigger);
    open = true;
    await Promise.resolve();
    // 첫 칸의 고른 항목으로 초점을 옮긴다(화살표로 바로 바꿀 수 있게)
    panel?.querySelector<HTMLInputElement>("input:checked")?.focus();
  }
  function hide(back = true) {
    if (!open) return;
    open = false;
    if (back) trigger?.focus();
  }

  function pickService(s: ServiceId) {
    if (s === service) return;
    if (s !== (ui.prefs.service ?? "Claude Code")) {
      ui.setPref("service", s);
      ui.setPref("model", null);
    }
    onadopt?.();
  }
  /** 이 대화에서만 쓰던 AI 의 계정·모델을 고르면 그 AI 를 앱 전체 선택으로 삼는다 */
  function adopt() {
    if (!own) return;
    ui.setPref("service", service);
    ui.pickAccount(service, account);
    ui.setPref("model", null);
    onadopt?.();
  }
</script>

<svelte:window
  onclick={(e) => { if (open && outside(e, ".opts-wrap")) hide(false); }}
/>

<div class="opts-wrap">
  <button bind:this={trigger} type="button" class="trigger" aria-haspopup="dialog" aria-expanded={open}
    title={t("AI 서비스·모델·생각할 시간·말투 고르기")}
    onclick={() => (open ? hide() : show())}>
    <!-- 읽어 주는 이름은 '요청 설정' 뒤에 지금 고른 값(보이는 글)이 이어진다 -->
    <span class="sr">{t("요청 설정")}</span>
    <ServiceIcon kind={svcKind(service)} size={16} />
    <span class="v strong">{accountName ? t("{service} ({name})", { service, name: accountName }) : service}</span>
    <span class="v">{modelLabel}</span>
    {#if hasEffort}<span class="v">{t("생각: {v}", { v: nameOf(effort) })}</span>{/if}
    <span class="v">{t("말투: {v}", { v: nameOf(tone) })}</span>
  </button>

  {#if open}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div bind:this={panel} class="pop" class:down={side.down} style:max-height="{side.max}px" role="dialog" aria-label={t("요청 설정")} tabindex="-1"
      onkeydown={(e) => { if (e.key === "Escape") { e.stopPropagation(); hide(); } }}
      onfocusout={(e) => { if (!(e.relatedTarget as Element | null)?.closest?.(".opts-wrap")) hide(false); }}>
      <fieldset>
        <legend>{t("AI 서비스")}</legend>
        {#each ui.services as s (s.id)}
          <label class="opt" class:on={s.id === service}>
            <input type="radio" name="opt-service-{uid}" value={s.id} checked={s.id === service} onchange={() => pickService(s.id)} />
            <ServiceIcon kind={svcKind(s.id)} size={18} />
            <span class="nm">{s.name}</span>
          </label>
        {/each}
        {#if accounts.length}
          <!-- 계정을 더했을 때만(이슈 252). 바꾸면 모델 목록·로그인 상태를 그 계정으로 다시 본다 -->
          <div class="sub" role="radiogroup" aria-label={t("계정")}>
            <span class="cap">{t("계정")}</span>
            <label class="opt" class:on={!account}>
              <input type="radio" name="opt-account-{uid}" value="" checked={!account} onchange={() => { adopt(); ui.pickAccount(service, null); }} />
              <span class="nm">{t("기본 계정")}</span>
            </label>
            {#each accounts as a (a.id)}
              <label class="opt" class:on={a.id === account}>
                <input type="radio" name="opt-account-{uid}" value={a.id} checked={a.id === account} onchange={() => { adopt(); ui.pickAccount(service, a.id); }} />
                <span class="nm">{a.name}</span>
              </label>
            {/each}
          </div>
        {/if}
      </fieldset>

      <fieldset>
        <legend>{t("모델")}</legend>
        {#each models as m (m.value ?? "")}
          <label class="opt two" class:on={m.value === model}>
            <input type="radio" name="opt-model-{uid}" value={m.value ?? ""} checked={m.value === model}
              onchange={() => { adopt(); ui.setPref("model", m.value ?? null); }} />
            <span class="nm">{t(m.label)}</span>
            {#if m.hint}<span class="note">{m.hint}</span>{/if}
          </label>
        {/each}
      </fieldset>

      <div class="seg-col">
        {#if hasEffort}
          <fieldset>
            <legend>{t("생각할 시간")}</legend>
            <div class="seg">
              {#each ui.efforts as f (f)}
                <label class:on={f === effort}>
                  <input type="radio" name="opt-effort-{uid}" value={f} checked={f === effort} onchange={() => ui.setPref("effort", f)} />
                  {nameOf(f)}
                </label>
              {/each}
            </div>
            <p class="note">{hintOf(EFFORT_HINT, effort)}</p>
          </fieldset>
        {/if}
        <fieldset>
          <legend>{t("답 말투")}</legend>
          <div class="seg">
            {#each TONES as tn (tn)}
              <label class:on={tn === tone}>
                <input type="radio" name="opt-tone-{uid}" value={tn} checked={tn === tone} onchange={() => ui.setPref("tone", tn)} />
                {nameOf(tn)}
              </label>
            {/each}
          </div>
          <p class="note">{hintOf(TONE_HINT, tone)}</p>
        </fieldset>
      </div>
    </div>
  {/if}
</div>

<style>
  .opts-wrap { position: relative; margin: 0 var(--gutter, 28px) 4px; }
  .trigger {
    display: inline-flex; align-items: center; gap: 4px 10px; flex-wrap: wrap; max-width: 100%;
    padding: 4px 10px; border: 1px solid transparent; border-radius: var(--r-md); background: none;
    color: var(--text-2); font: inherit; font-size: var(--fs-small); cursor: pointer; text-align: left;
  }
  .trigger:hover, .trigger[aria-expanded="true"] { background: var(--surface-hover); color: var(--text-1); }
  .trigger .v { white-space: nowrap; }
  .trigger .strong { color: var(--text-1); }
  .pop {
    position: absolute; left: 0; bottom: calc(100% + 6px); z-index: 6; width: min(640px, 100%);
    overflow-y: auto; padding: 12px;
    display: grid; grid-template-columns: repeat(auto-fit, minmax(190px, 1fr)); gap: 12px 16px; align-items: start;
    border: 1px solid var(--border-strong); border-radius: var(--r-lg); background: var(--surface); box-shadow: var(--shadow-pop);
  }
  .pop.down { bottom: auto; top: calc(100% + 6px); }
  fieldset { margin: 0; padding: 0; border: 0; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  legend, .cap { padding: 0 0 6px; font-size: var(--fs-tiny); font-weight: 600; color: var(--text-3); }
  .sub { display: flex; flex-direction: column; gap: 2px; margin-top: 10px; }
  .opt {
    display: grid; grid-template-columns: auto 1fr; align-items: center; gap: 2px 8px;
    padding: 6px 8px; border-radius: var(--r-sm); cursor: pointer; font-size: var(--fs-small); color: var(--text-1);
    word-break: keep-all;
  }
  .opt.two { grid-template-columns: 1fr; }
  .opt:hover { background: var(--surface-hover); }
  .opt.on { background: var(--surface-selected); color: var(--text-1); font-weight: 600; }
  .opt .note { font-weight: 400; }
  .note { margin: 0; font-size: var(--fs-tiny); color: var(--text-2); word-break: keep-all; text-wrap: pretty; }
  .seg-col { display: flex; flex-direction: column; gap: 14px; }
  .seg { flex-wrap: wrap; align-self: flex-start; margin-bottom: 6px; }
  /* 라디오 동그라미는 숨기고 줄 전체를 누르게 한다. 키보드 초점은 줄에 보인다 */
  input[type="radio"] { position: absolute; opacity: 0; width: 1px; height: 1px; pointer-events: none; }
  .opt:has(input:focus-visible) { outline: 2px solid var(--focus); outline-offset: 1px; }
</style>
