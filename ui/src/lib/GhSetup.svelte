<script lang="ts">
  // gh 가 없을 때 앱 안에서 받아 두기(이슈 414). GitHub 공식 배포처에서 받아 확인값·서명을 맞추고 내 폴더에 둔다.
  // 끝나면 ondone 으로 다시 불러와 'GitHub 로그인'(GhLogin)으로 이어진다. 받아 둘 수 없는 운영체제는 설치 안내 페이지로.
  // 진행과 결과는 installs 에 있어서, 칸을 바꿨다 돌아와도 이어 보인다(이슈 428).
  import { onMount, untrack } from "svelte";
  import { api, errText } from "../app";
  import Icon from "./Icon.svelte";
  import { installs } from "./installs.svelte";
  import { ui } from "./store.svelte";
  import { t } from "../i18n/index.svelte";

  let { ondone = () => {} }: { ondone?: () => void } = $props();

  const GUIDE = "https://cli.github.com/";
  const gh = installs.gh;
  let installable = $state<boolean | null>(null);

  onMount(() => {
    void gh.sync();
    api.ghInstallable().then((v) => (installable = !!v), () => (installable = false));
  });

  // 보고 있는 동안 설치가 끝나면 알리고 다시 불러오게 한다
  let seen = gh.done;
  $effect(() => {
    if (gh.done === seen) return;
    seen = gh.done;
    untrack(ondone);
  });
  const guide = () => api.openUrl(GUIDE).catch((e) => ui.say(errText(e), true));
</script>

<div class="gh">
  {#if installable}
    {#if gh.busy}
      <p class="live" role="status"><span class="spin" aria-hidden="true"></span>{t("GitHub 공식 배포처에서 받고 있어요(1분 안팎).")}</p>
      <div class="acts"><button class="btn" type="button" onclick={() => gh.cancel()}>{t("취소")}</button></div>
    {:else}
      <p>{t("'설치하기'를 누르면 GitHub 공식 배포처에서 받아 내 폴더에 둬요. 관리자 암호는 필요 없어요.")}</p>
      {#if gh.msg?.err}<p class="err" role="alert">{gh.msg.text}</p>{/if}
      <div class="acts">
        <button class="btn primary" type="button" onclick={() => gh.run()}>{t("설치하기")}</button>
        {#if gh.msg?.err}<button class="link" type="button" onclick={guide}>{t("설치 안내 보기")}<Icon name="external" size={12} /></button>{/if}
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
  .spin { flex: none; width: 12px; height: 12px; border-radius: 50%; border: 2px solid var(--border-strong); border-top-color: var(--text-2); animation: spin .9s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
  @media (prefers-reduced-motion: reduce) { .spin { animation: none; } }
  .acts { display: flex; flex-wrap: wrap; align-items: center; gap: 6px 14px; }
  .btn { display: inline-flex; align-items: center; padding: 6px 12px; white-space: nowrap; }
  .link { display: inline-flex; align-items: center; gap: 4px; border: 0; background: none; padding: 0; color: var(--text-1); text-underline-offset: 3px; text-decoration-color: var(--border-strong); cursor: pointer; text-decoration: underline; font-size: var(--fs-small); }
</style>
