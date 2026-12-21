<script lang="ts">
  // gh 가 없을 때 앱 안에서 받아 두기(이슈 414). GitHub 공식 배포처에서 받아 확인값·서명을 맞추고 내 폴더에 둔다.
  // 끝나면 ondone 으로 다시 불러와 'GitHub 로그인'(GhLogin)으로 이어진다. 받아 둘 수 없는 운영체제는 설치 안내 페이지로.
  import { onMount } from "svelte";
  import { api, errText } from "../app";
  import Icon from "./Icon.svelte";
  import { ui } from "./store.svelte";
  import { t } from "../i18n/index.svelte";

  let { ondone = () => {} }: { ondone?: () => void } = $props();

  const GUIDE = "https://cli.github.com/";
  let installable = $state<boolean | null>(null);
  let busy = $state(false);
  let err = $state<string | null>(null);

  onMount(() => {
    api.ghInstallable().then((v) => (installable = !!v), () => (installable = false));
  });

  async function install() {
    busy = true;
    err = null;
    try {
      const done = await api.ghInstall();
      if (done === null) return; // 취소: 실패가 아니니 처음 화면으로
      ui.say(done);
      ondone();
    } catch (e) {
      err = errText(e);
    } finally {
      busy = false;
    }
  }
  const guide = () => api.openUrl(GUIDE).catch((e) => ui.say(errText(e), true));
</script>

<div class="gh">
  {#if installable}
    {#if busy}
      <p class="live" role="status"><span class="spin" aria-hidden="true"></span>{t("GitHub 공식 배포처에서 받고 있어요(1분 안팎).")}</p>
      <div class="acts"><button class="btn" type="button" onclick={() => api.ghInstallCancel().catch((e) => ui.say(errText(e), true))}>{t("취소")}</button></div>
    {:else}
      <p>{t("'설치하기'를 누르면 GitHub 공식 배포처에서 받아 내 폴더에 둬요. 관리자 암호는 필요 없어요.")}</p>
      {#if err}<p class="err" role="alert">{err}</p>{/if}
      <div class="acts">
        <button class="btn primary" type="button" onclick={install}>{t("설치하기")}</button>
        {#if err}<button class="link" type="button" onclick={guide}>{t("설치 안내 보기")}<Icon name="external" size={12} /></button>{/if}
      </div>
    {/if}
  {:else if installable === false}
    <p>{t("설치 안내 페이지를 따라 gh 를 설치해 주세요.")}</p>
    <div class="acts"><button class="link" type="button" onclick={guide}>{t("설치 안내 보기")}<Icon name="external" size={12} /></button></div>
  {/if}
</div>

<style>
  .gh { display: flex; flex-direction: column; gap: 8px; word-break: keep-all; }
  p { margin: 0; color: var(--text-2); font-size: var(--fs-small); text-wrap: pretty; }
  .err { color: var(--danger-text); }
  .live { display: flex; align-items: center; gap: 8px; }
  .spin { flex: none; width: 12px; height: 12px; border-radius: 50%; border: 2px solid var(--border-strong); border-top-color: var(--accent); animation: spin .9s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
  @media (prefers-reduced-motion: reduce) { .spin { animation: none; } }
  .acts { display: flex; flex-wrap: wrap; align-items: center; gap: 6px 14px; }
  .btn { display: inline-flex; align-items: center; font-weight: 500; font-size: var(--fs-small); color: var(--text-1); background: var(--surface); border: 1px solid var(--border-strong); border-radius: var(--r-md); padding: 6px 12px; cursor: pointer; white-space: nowrap; }
  .btn.primary { background: var(--primary); color: var(--text-on-primary); border-color: var(--primary); }
  .link { display: inline-flex; align-items: center; gap: 4px; border: 0; background: none; padding: 0; color: var(--accent-text); cursor: pointer; text-decoration: underline; font-size: var(--fs-small); }
</style>
