<script lang="ts" module>
  import { t, tk } from "../i18n/index.svelte";
  // 엔진이 보내는 사용량 칸 이름(한국어 값 그대로 옴, 화면이 "5시간"으로 대표 칸을 찾음). 보일 때만 번역한다
  const WINDOW_NAMES: readonly string[] = [tk("5시간"), tk("주간"), tk("주간 (Opus)"), tk("주간 (Sonnet)")];
  /** 사용량 칸 이름을 지금 언어로. 모르는 이름(엔진이 만든 "3일" 등)은 그대로 */
  export function windowName(name: string): string {
    return WINDOW_NAMES.includes(name) ? t(name) : name;
  }
  /** 초기화까지 남은 시간(짧게): "2시간 3분", "2일 10시간", "12분" */
  export function leftShort(at: number | null, now: number): string {
    if (!at) return "";
    const s = Math.max(0, Math.round(at - now));
    const d = Math.floor(s / 86400), h = Math.floor((s % 86400) / 3600), m = Math.floor((s % 3600) / 60);
    if (d) return t("{d}일 {h}시간", { d, h });
    if (h) return t("{h}시간 {m}분", { h, m });
    return t("{m}분", { m });
  }
  /** 몇 분 전에 받은 값인지 */
  export function agoShort(at: number, now: number): string {
    const s = Math.max(0, now - at);
    if (s < 60) return t("방금 받음");
    if (s < 3600) return t("{n}분 전에 받음", { n: Math.floor(s / 60) });
    return t("{n}시간 전에 받음", { n: Math.floor(s / 3600) });
  }
</script>

<script lang="ts">
  // 왼쪽 아래 늘 보이는 사용량 줄. 서비스마다 아이콘과 5시간 사용 %를 보이고, 누르면 서비스별 요약·자세히를 펼친다.
  import { hasLimits, limitKey, svcKind, type ServiceId, type Window } from "../app";
  import Icon from "./Icon.svelte";
  import ServiceIcon from "./ServiceIcon.svelte";
  import { ui } from "./store.svelte";

  /** 사용량 한 줄: 서비스와 계정(기본 계정은 null, 이슈 252) */
  type Entry = { id: ServiceId; account: string | null; name: string };

  let open = $state(false);
  let detail = $state<Entry | null>(null);
  let box = $state<HTMLDivElement>();

  const kind = svcKind;
  /** quiet: 받은 값이 하나도 없으면 줄을 그리지 않는다(왼쪽 목록 아래, 이슈 431) */
  let { quiet = false }: { quiet?: boolean } = $props();
  /** 한도를 알려 주는 서비스만 보인다(Gemini CLI 는 빠짐, 이슈 253) */
  const shown = $derived(ui.services.filter((s) => hasLimits(s.id)));
  /** 펼친 목록: 서비스마다 기본 계정과 더한 계정 */
  const entries = $derived<Entry[]>(shown.flatMap((sv) => [
    { id: sv.id, account: null, name: sv.name },
    ...ui.accountsOf(sv.id).map((a) => ({ id: sv.id, account: a.id, name: t("{service} ({name})", { service: sv.name, name: a.name }) })),
  ]));
  const limitOf = (id: ServiceId, account: string | null) => ui.limits.find((l) => l.service === limitKey(id, account));
  /** 대표 값: 5시간 칸, 없으면 첫 칸. 접힌 줄은 입력창에서 고른 계정의 값을 보인다 */
  const main = (id: ServiceId, account: string | null = ui.accountOf(id)): Window | undefined => {
    const w = limitOf(id, account)?.windows ?? [];
    // i18n-ok: 엔진이 보내는 사용량 칸 이름과 비교
    return w.find((x) => x.name === "5시간") ?? w[0];
  };
  // 확정 시안: 평소 초록, 80% 를 넘으면 주황
  const tone = (used: number) => (used >= 80 ? "warn" : "ok");

  $effect(() => {
    if (!open) return;
    const close = (e: MouseEvent) => { if (box && !box.contains(e.target as Node)) open = false; };
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") open = false; };
    document.addEventListener("mousedown", close);
    document.addEventListener("keydown", esc);
    return () => { document.removeEventListener("mousedown", close); document.removeEventListener("keydown", esc); };
  });
</script>

{#if !quiet || open || shown.some((sv) => main(sv.id))}
<div class="wrap" bind:this={box}>
  <button class="bar" type="button" aria-expanded={open} aria-haspopup="dialog" onclick={() => { open = !open; detail = null; }}
    title={t("요금제 사용량")}>
    <span class="lbl">{t("사용")}</span>
    {#each shown as sv (sv.id)}
      {@const w = main(sv.id)}
      <span class="svc">
        <ServiceIcon kind={kind(sv.id)} size={16} />
        {#if w}<b class={tone(w.used)}>{Math.round(w.used)}<small>%</small></b>{:else}<span class="dash" role="img" aria-label={t("값 없음")}></span>{/if}
      </span>
    {/each}
    {#if ui.refreshingUsage}<span class="spin" aria-label={t("받는 중")}><Icon name="refresh" size={13} /></span>{/if}
  </button>

  {#if open}
    <div class="pop" role="dialog" aria-label={t("요금제 사용량")}>
      {#if detail}
        {@const d = detail}
        {@const lim = limitOf(d.id, d.account)}
        <div class="head">
          <button class="ib" type="button" aria-label={t("뒤로")} onclick={() => (detail = null)}><svg viewBox="0 0 16 16" aria-hidden="true"><path d="M10 3.5 5.5 8l4.5 4.5" /></svg></button>
          <ServiceIcon kind={kind(d.id)} size={20} /><b>{d.name}</b>
          <span class="when">{lim ? agoShort(lim.at, ui.now) : ""}</span>
          <button class="ib" type="button" aria-label={t("새로 받기")} disabled={!!ui.refreshingUsage} onclick={() => ui.refreshUsage(d.id, false, d.account)}><Icon name="refresh" size={14} /></button>
        </div>
        <div class="list">
          {#each lim?.windows ?? [] as w (w.name)}
            <div class="win">
              <div class="wrow"><b>{windowName(w.name)}</b><b>{Math.round(w.used)}%</b></div>
              <div class="meter"><i class={tone(w.used)} style="width:{Math.min(100, w.used)}%"></i></div>
              {#if w.resets_at}<div class="reset">{t("{left} 후 초기화", { left: leftShort(w.resets_at, ui.now) })}</div>{/if}
            </div>
          {:else}
            <p class="empty">{t("아직 받은 값이 없어요. ↻ 를 누르면 가장 작은 모델로 짧은 요청을 한 번 보내 받아요.")}</p>
          {/each}
        </div>
      {:else}
        <div class="head">
          <b>{t("사용량")}</b><span class="when">{t("요금제 한도")}</span>
        </div>
        <div class="list">
          {#each entries as en (limitKey(en.id, en.account))}
            {@const w = main(en.id, en.account)}
            <button class="row" type="button" onclick={() => (detail = en)}>
              <ServiceIcon kind={kind(en.id)} size={22} />
              <span class="name">{en.name}</span>
              {#if w}
                <span class="left">{leftShort(w.resets_at, ui.now)}</span>
                <span class="mini"><i class={tone(w.used)} style="width:{Math.min(100, w.used)}%"></i></span>
                <b class="pct">{Math.round(w.used)}%</b>
              {:else}
                <span class="left">{t("값 없음")}</span>
              {/if}
              <svg class="chev" viewBox="0 0 16 16" aria-hidden="true"><path d="M6 3.5 10.5 8 6 12.5" /></svg>
            </button>
          {/each}
        </div>
        <button class="foot" type="button" onclick={() => { open = false; ui.openSettings("usage"); }}>
          {t("사용량 자세히 보기")}<svg class="chev" viewBox="0 0 16 16" aria-hidden="true"><path d="M6 3.5 10.5 8 6 12.5" /></svg>
        </button>
      {/if}
    </div>
  {/if}
</div>
{/if}

<style>
  .wrap { position: relative; }
  .bar {
    width: 100%; display: flex; align-items: center; gap: 12px; padding: 7px 8px; border: 0; border-radius: var(--r-md);
    background: none; cursor: pointer; color: var(--text-2); font-size: var(--fs-small);
  }
  .bar:hover, .bar[aria-expanded="true"] { background: var(--surface-hover); }
  .bar:focus-visible { outline: 2px solid var(--focus); outline-offset: 1px; }
  .lbl { color: var(--text-3); }
  .svc { display: inline-flex; align-items: center; gap: 5px; }
  .svc b { font-weight: 600; font-variant-numeric: tabular-nums; color: var(--text-1); }
  .svc b small { font-size: var(--fs-tiny); font-weight: 500; color: var(--text-3); }
  .svc b.warn { color: var(--accent-text); }
  /* 줄표 글자(–)는 줄 가운데보다 아래에 그려져 옆 아이콘과 어긋났다: 가운데에 놓이는 막대로 그린다 */
  .dash { width: 8px; height: 1.5px; border-radius: 1px; background: var(--text-3); }
  .spin { display: inline-grid; margin-left: auto; color: var(--text-3); animation: sp 1s linear infinite; }
  @keyframes sp { to { transform: rotate(360deg); } }
  @media (prefers-reduced-motion: reduce) { .spin { animation: none; } }

  .pop {
    position: absolute; left: 0; bottom: calc(100% + 6px); width: 340px; z-index: 30;
    background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-xl);
    border-color: var(--border-strong); overflow: hidden; box-shadow: var(--shadow-pop);
  }
  .head { display: flex; align-items: center; gap: 8px; padding: 14px 16px 10px; }
  .head b { font-weight: 650; }
  .when { color: var(--text-3); font-size: var(--fs-small); margin-left: auto; }
  .list { display: flex; flex-direction: column; padding: 0 6px 6px; }
  .row {
    display: flex; align-items: center; gap: 10px; padding: 10px; border: 0; background: none; border-radius: var(--r-md);
    cursor: pointer; text-align: left; color: var(--text-1); font-size: var(--fs-body);
  }
  .row:hover { background: var(--surface-hover); }
  .name { flex: 1; min-width: 0; font-weight: 600; }
  .left { color: var(--text-3); font-size: var(--fs-small); white-space: nowrap; }
  .mini { width: 56px; height: 5px; border-radius: 3px; background: var(--surface-hover); overflow: hidden; flex: none; }
  .mini i, .meter i { display: block; height: 100%; border-radius: 3px; }
  .pct { width: 40px; text-align: right; font-variant-numeric: tabular-nums; }
  i.ok { background: var(--success); }
  i.warn { background: var(--accent); }
  i.bad { background: var(--danger); }
  .chev { width: 14px; height: 14px; flex: none; fill: none; stroke: var(--text-3); stroke-width: 1.6; stroke-linecap: round; stroke-linejoin: round; }
  .win { padding: 10px; display: flex; flex-direction: column; gap: 7px; }
  .wrow { display: flex; justify-content: space-between; gap: 8px; font-size: var(--fs-small); color: var(--text-2); }
  .wrow b { color: var(--text-1); }
  .reset { color: var(--text-3); font-size: var(--fs-tiny); }
  .meter { height: 6px; border-radius: 3px; background: var(--surface-hover); overflow: hidden; }
  .empty { margin: 4px 10px 10px; color: var(--text-3); font-size: var(--fs-small); text-wrap: pretty; word-break: keep-all; }
  .foot {
    width: 100%; display: flex; align-items: center; justify-content: space-between; padding: 12px 16px; border: 0;
    border-top: 1px solid var(--border); background: none; cursor: pointer; color: var(--text-1); font-size: var(--fs-small);
  }
  .foot:hover { background: var(--surface-hover); }
  .ib {
    width: 26px; height: 26px; display: grid; place-items: center; border: 0; background: none; border-radius: var(--r-sm);
    color: var(--text-2); cursor: pointer; flex: none;
  }
  .ib:hover { background: var(--surface-hover); }
  .ib:disabled { opacity: .5; cursor: default; }
  .ib svg { width: 14px; height: 14px; fill: none; stroke: currentColor; stroke-width: 1.6; stroke-linecap: round; stroke-linejoin: round; }
</style>
