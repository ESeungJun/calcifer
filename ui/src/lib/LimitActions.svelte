<script lang="ts">
  // 한도 카드의 안내와 버튼(이슈 120·481): 언제 풀리는지, 지금 어디까지 됐는지, 어떻게 이을지.
  // `resume` 은 엔진이 이 카드로 이어 할 수 있다고 한 때만 있다. 없으면(지난 카드) 안내만 보인다
  import { api, type HandoffTargets, type Resume, type ServiceId, type Target, type View } from "../app";
  import { limitOf, type Why } from "./carry";
  import { ui } from "./store.svelte";
  import { upcoming } from "./time";
  import { t } from "../i18n/index.svelte";

  let { id, v, resume = null, handing = null, now, oncarry, onlater, onsize = (change) => change() }: {
    id: string; v: View; resume?: Resume | null;
    /** 자동으로 넘기는 중이면 넘겨받을 AI */
    handing?: ServiceId | null;
    now: number;
    /** 지금 잇는다. to 가 없으면 멈춘 AI 로. 못 보냈으면 false */
    oncarry?: (to?: Target) => Promise<boolean>;
    /** 풀리면 잇기로 예약 */
    onlater?: (at: number) => void;
    /** 카드 높이가 바뀌는 일. 맨 아래를 보고 있었으면 계속 붙어 있게 한다 */
    onsize?: (change: () => void) => void;
  } = $props();

  const lim = $derived(limitOf(v));
  const soon = $derived(!!lim.at && lim.at > now);
  const scheduled = $derived(resume ? (ui.resume[id] ?? null) : null);
  const resend = $derived(resume?.kind === "resend");
  const card = $derived(resume?.card ?? null);

  /** 이어받을 수 있는 다른 AI. 확인하는 동안(null)은 아무 말도 하지 않는다 */
  let targets = $state<HandoffTargets | null>(null);
  /** 누른 버튼. 보내는 동안 모두 잠근다 */
  let pressed = $state<string | null>(null);
  $effect(() => {
    const at = id;
    void ui.prefs.accounts; // 고른 계정이 바뀌면 다시 본다
    if (card === null) {
      targets = null;
      pressed = null;
      return;
    }
    let on = true;
    const look = () =>
      api.handoffTargets(at)
        .then((x) => { if (on && x) onsize(() => (targets = x)); })
        .catch(() => {});
    // 설정·브라우저에서 연결하고 돌아오면 버튼이 생기게
    const back = () => { if (!targets?.ready.length) void look(); };
    void look();
    window.addEventListener("focus", back);
    return () => {
      on = false;
      window.removeEventListener("focus", back);
    };
  });
  const others = $derived(targets?.ready ?? []);
  const companies = $derived(
    others.map((o) => ui.services.find((s) => s.id === o.service)?.company ?? o.service).join(t(" 또는 ")),
  );

  async function press(key: string, to?: Target) {
    if (pressed || !oncarry) return;
    pressed = key;
    if (!(await oncarry(to))) pressed = null;
  }

  function why(k: Why, ai: string): string {
    switch (k) {
      case "used": return t("{ai} 사용량도 다 써서 넘기지 못했어요.", { ai });
      case "gone": return t("{ai} 연결이 끊겨 넘기지 못했어요.", { ai });
      case "policy": return t("관리자 정책으로 {ai} 를 쓸 수 없어 넘기지 못했어요.", { ai });
      case "same": return t("넘길 AI 로 고른 {ai} 가 멈춰서 넘길 곳이 없어요.", { ai });
      case "secret": return t("기록에 남기지 않는 대화라 자동으로 넘기지 않았어요.");
      case "source": return t("이 일은 자동으로 넘기지 않아요.");
      case "unknown": return t("언제 풀리는지 알 수 없어 자동으로 넘기지 않았어요.");
      case "once": return t("이미 한 번 자동으로 넘긴 일이라 이번에는 물어봐요.");
      default: return t("{ai} 로 넘기기를 시작하지 못했어요.", { ai });
    }
  }
  const failed = $derived(resume && lim.failed ? why(lim.failed, lim.to) : "");
  const standing = $derived.by(() => {
    switch (resume?.state) {
      case "before":
        // '믿고 맡기기'면 같은 AI 는 계획을 묻지 않고 바꾼다
        return ui.prefs.confirm === "trust" ? t("파일은 아직 바꾸지 않았어요.") : t("파일은 아직 바꾸지 않았어요. 바꾸기 전에 계획을 보여 드려요.");
      case "changed": return t("바꾼 파일은 두고 남은 일만 해요. 먼저 남은 계획을 보여 드려요.");
      case "check": return t("파일은 다 바꿨고 안전 점검만 남았어요.");
      case "reverted": return t("되돌린 상태에서 다시 계획해요.");
      default: return "";
    }
  });
</script>

{#snippet connect()}
  <button class="link in" type="button" onclick={() => ui.openSettings("general")}>{t("연결하기")}</button>
{/snippet}

{#snippet again(look: string)}
  <button class={look} type="button" disabled={!!pressed} onclick={() => press("now")}>
    {pressed === "now" ? t("보내는 중") : resend ? t("지금 다시 보내기") : t("지금 이어 하기")}
  </button>
{/snippet}

{#if handing}
  <p class="when" role="status">{t("{ai} 로 넘기는 중이에요.", { ai: handing })}</p>
  <div class="acts"><button class="btn" type="button" onclick={() => api.stop(id)}>{t("취소")}</button></div>
{:else}
  {#if failed}
    <p class="when">{failed}{#if lim.failed === "gone"}{" "}{@render connect()}{/if}</p>
  {/if}
  <p class="when" class:calm={!!failed}>
    {lim.at && soon ? t("{when}에 풀려요.", { when: upcoming(lim.at, now) }) : lim.at ? t("한도가 풀렸어요.") : t("언제 풀리는지 알 수 없어요.")}
  </p>
  {#if resume && oncarry}
    {#if scheduled}
      <p class="line">{resend
        ? t("{when}에 이 요청을 다시 보내요. 파일은 그때 상태 그대로 두고 보내요.", { when: upcoming(scheduled, now) })
        : t("{when}에 {ai} 로 이어서 해요. 파일은 그때 상태 그대로 두고 해요.", { when: upcoming(scheduled, now), ai: lim.service })}</p>
      <p class="line">{t("Calcifer 를 끄면 예약이 사라지고, 컴퓨터가 잠들어 있으면 깨어난 뒤 보내요.")}</p>
    {:else}
      <p class="line">{standing}</p>
    {/if}
    {#if others.length}
      <p class="line">{t("다른 AI 로 이어 하면 이 대화와 폴더의 파일을 {company} 로 보내고, 그 AI 의 사용량을 써요.", { company: companies })}</p>
    {/if}
    <div class="acts">
      <!-- 첫 자리는 고정이다. 다른 회사로 보내는 버튼은 늘 그 뒤에 더해, 누르려던 버튼과 자리가 바뀌지 않게 한다 -->
      {#if scheduled}
        <button class="btn" type="button" disabled={!!pressed} onclick={() => onsize(() => ui.cancelResume(id))}>{t("예약 취소")}</button>
      {:else if soon}
        <button class="btn primary" type="button" disabled={!!pressed} onclick={() => onsize(() => lim.at && onlater?.(lim.at))}>{resend ? t("풀리면 다시 보내기") : t("풀리면 이어 하기")}</button>
      {:else}
        {@render again(lim.at ? "btn primary" : "btn")}
      {/if}
      {#each others as o (o.service)}
        <button class="btn" type="button" disabled={!!pressed} onclick={() => press(o.service, o)}>{pressed === o.service ? t("보내는 중") : t("{ai} 로 이어 하기", { ai: o.service })}</button>
      {/each}
      {#if soon && !scheduled}{@render again(targets && !others.length ? "btn" : "link sub")}{/if}
    </div>
    {#if targets?.connect}
      <p class="hint">{t("다른 AI 를 연결해 두면 기다리지 않고 이어 할 수 있어요.")}{" "}{@render connect()}</p>
    {/if}
  {/if}
{/if}

<style>
  .when { margin: 0; font-weight: 500; word-break: keep-all; }
  .when.calm { font-weight: 400; margin-top: 4px; }
  .line { margin: 4px 0 0; color: var(--text-2); word-break: keep-all; text-wrap: pretty; }
  .hint { margin: 8px 0 0; font-size: var(--fs-small); color: var(--text-3); text-wrap: pretty; }
  .acts { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; margin-top: 12px; }
  .acts .link { margin-left: 4px; }
</style>
