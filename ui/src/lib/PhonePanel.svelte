<script lang="ts">
  // 오른쪽 패널 '폰 화면' 칸(이슈 152): 켜져 있는 에뮬레이터·시뮬레이터·폰의 화면을 1.5초마다 새로 보여 준다.
  // 1단계는 보기만 한다. 패널을 닫거나 다른 칸으로 가면 받기를 멈춘다.
  import { onDestroy } from "svelte";
  import { api, errText, type PhoneDevice } from "../app";
  import { t } from "../i18n/index.svelte";

  const EVERY = 1500;

  let devices = $state<PhoneDevice[] | null>(null);
  let pick = $state("");
  let shot = $state<string | null>(null);
  let error = $state("");
  let paused = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let gone = false;

  const current = $derived(devices?.find((d) => `${d.kind}:${d.id}` === pick) ?? null);

  async function find() {
    devices = null;
    error = "";
    devices = await api.phoneList().catch(() => []);
    if (!devices.some((d) => `${d.kind}:${d.id}` === pick)) pick = devices[0] ? `${devices[0].kind}:${devices[0].id}` : "";
  }

  async function grab() {
    clearTimeout(timer);
    const d = current;
    if (!d || paused || gone) return;
    try {
      shot = await api.phoneShot(d.kind, d.id);
      error = "";
      timer = setTimeout(grab, EVERY);
    } catch (e) {
      // 받지 못하면 계속 두드리지 않고 멈춘 뒤 '다시 찾기'를 보여 준다
      error = errText(e);
    }
  }

  $effect(() => {
    void current;
    void paused;
    shot = null;
    grab();
  });

  find();
  onDestroy(() => {
    gone = true;
    clearTimeout(timer);
  });
</script>

<div class="phone">
  {#if devices === null}
    <p class="hint">{t("켜져 있는 기기를 찾는 중…")}</p>
  {:else if !devices.length}
    <p class="hint">{t("켜져 있는 안드로이드 에뮬레이터·폰이나 iOS 시뮬레이터가 없어요. 폰 앱을 만들 때 기기를 켜면 여기서 화면을 볼 수 있어요.")}</p>
    <button class="btn" type="button" onclick={find}>{t("다시 찾기")}</button>
  {:else}
    {#if devices.length > 1}
      <select bind:value={pick} aria-label={t("볼 기기")}>
        {#each devices as d (`${d.kind}:${d.id}`)}
          <option value={`${d.kind}:${d.id}`}>{d.name}</option>
        {/each}
      </select>
    {:else}
      <p class="name">{devices[0].name}</p>
    {/if}
    {#if error}
      <p class="err" role="alert">{error}</p>
      <button class="btn" type="button" onclick={find}>{t("다시 찾기")}</button>
    {:else if shot}
      <img src={shot} alt={t("{name} 화면", { name: current?.name ?? t("기기") })} />
    {:else}
      <p class="hint">{t("화면을 받는 중…")}</p>
    {/if}
    <div class="acts">
      <button class="btn" type="button" onclick={() => (paused = !paused)}>{paused ? t("다시 보기") : t("멈추기")}</button>
      <span class="sub">{t("보기만 해요. 누르기는 기기 창에서 해 주세요.")}</span>
    </div>
  {/if}
</div>

<style>
  .phone { display: flex; flex-direction: column; gap: 8px; padding: 10px; word-break: keep-all; }
  .hint, .sub { margin: 0; color: var(--text-3); text-wrap: pretty; }
  .name { margin: 0; font-weight: 500; }
  .err { margin: 0; color: var(--danger-text); text-wrap: pretty; }
  img { width: 100%; height: auto; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--surface); }
  select { width: 100%; font: inherit; color: var(--text-1); background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-md); padding: 5px 8px; }
  .acts { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  .btn { align-self: flex-start; font: inherit; font-weight: 500; color: var(--text-1); background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-md); padding: 5px 10px; cursor: pointer; }
</style>
