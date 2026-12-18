<script lang="ts">
  import More from "./More.svelte";
  import { t } from "../i18n/index.svelte";
  // 함께 쓰는 작업 공간(이슈 248): 여러 사람이 함께 쓰는 폴더(iCloud Drive·Dropbox·NAS 등)에서
  // 나누기를 켜면 같은 폴더를 쓰는 사람끼리 대화 목록과 결과를 읽기만으로 본다.
  // 바꾸는 단계는 다른 사람이 바꾸는 동안 기다려서 서로의 파일을 덮어쓰지 않는다.
  import { api, errText, type TeamView } from "../app";
  import { ui } from "./store.svelte";
  import { ago } from "./time";

  let { id, onclose }: { id: string; onclose: () => void } = $props();
  let view = $state<TeamView | null>(null);
  let name = $state("");
  let busy = $state(false);
  let seq = 0;
  let filled = false;

  // 처음 읽기 실패만 알린다(열어 둔 동안 다시 읽기가 실패할 때마다 알림이 쌓이지 않게)
  function load(first = false) {
    const n = ++seq;
    api.teamGet(id)
      .then((v) => {
        if (n !== seq) return;
        view = v;
        // 이름 칸은 처음 한 번만 채운다(적는 중에 다시 읽기가 덮지 않게)
        if (!filled) {
          name = v.name;
          filled = true;
        }
      })
      .catch((e) => first && ui.say(errText(e), true));
  }
  $effect(() => {
    load(true);
    // 다른 사람의 Calcifer 가 쓴 것은 함께 쓰는 폴더가 맞춰 주는 대로 들어오니 열어 둔 동안 가끔 다시 읽는다
    const timer = setInterval(load, 15000);
    return () => clearInterval(timer);
  });

  async function act(f: () => Promise<TeamView>) {
    busy = true;
    const n = ++seq;
    try {
      const v = await f();
      if (n === seq) view = v;
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      busy = false;
    }
  }

  async function leave() {
    if (!(await ui.ask(t("나누기를 끊을까요? 이 폴더를 함께 쓰는 사람들에게 내 대화가 더는 보이지 않아요. 내 컴퓨터의 대화는 그대로예요. 폴더를 맞추는 서비스의 지난 기록에는 남을 수 있어요."), t("끊기"), t("취소")))) return;
    act(() => api.teamLeave(id));
  }

  const now = () => Math.floor(Date.now() / 1000);
  const said = (kind: string) => (kind === "mine" ? t("요청") : kind === "plan" ? t("변경 계획") : kind === "summary" ? t("바꾼 것") : t("답변"));
</script>

<div class="veil" role="presentation" onclick={onclose}>
  <div class="box" role="dialog" aria-modal="true" aria-label={t("함께 쓰기")} tabindex="-1"
    onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.key === "Escape" && onclose()}>
    <h2>{t("함께 쓰기")}{#if view?.folder}<small>{view.folder}</small>{/if}</h2>
    <p><More text={t("이 폴더를 iCloud Drive·Dropbox·NAS 처럼 여러 사람이 함께 쓰는 곳에 두고 나누기를 켜면, 같은 폴더를 쓰는 사람끼리 대화와 결과를 볼 수 있어요. 한 사람이 파일을 바꾸는 동안 다른 사람의 변경은 기다려요.")} /></p>

    {#if !view}
      <p>{t("살펴보는 중이에요.")}</p>
    {:else}
      {#if view.busy}
        <p class="warn" role="status">{view.joined
          ? t("{name} 님이 지금 이 폴더를 바꾸는 중이에요. 내 변경은 끝날 때까지 기다려요.", { name: view.busy })
          : t("{name} 님이 지금 이 폴더를 바꾸는 중이에요. 나누기를 켜야 서로 기다려요.", { name: view.busy })}</p>
      {/if}

      <div class="me">
        <label class="field">
          <span>{t("다른 사람에게 보일 내 이름")}</span>
          <input type="text" maxlength="40" bind:value={name} placeholder={t("예: 민지")} />
        </label>
        {#if view.joined}
          <div class="acts">
            <button class="btn" type="button" disabled={busy || !name.trim() || name.trim() === view.name} onclick={() => act(() => api.teamJoin(id, name))}>{t("이름 바꾸기")}</button>
            <button class="btn ghost" type="button" disabled={busy} onclick={leave}>{t("나누기 끊기")}</button>
          </div>
          <small>{t("이 폴더의 내 대화를 나누는 중이에요. 기록 남기지 않는 대화는 나누지 않아요.")}</small>
        {:else}
          <div class="acts">
            <button class="btn primary" type="button" disabled={busy || !name.trim()} onclick={() => act(() => api.teamJoin(id, name))}>{t("나누기 켜기")}</button>
          </div>
          <small><More text={t("켜면 이 폴더 안 '.calcifer-team' 에 내 대화 목록과 결과가 적혀요. 기록 남기지 않는 대화는 나누지 않아요.")} /></small>
        {/if}
      </div>

      <h3>{t("함께 쓰는 사람")}</h3>
      <div class="list">
        {#each view.others as m (m.id)}
          <section class="member">
            <div class="who"><b>{m.name || t("이름 없음")}</b>{#if view.others.filter((o) => o.name === m.name).length > 1}<small>({m.id.slice(0, 4)})</small>{/if}<small>{ago(m.updated, now())}</small></div>
            {#each m.sessions as s, si (si)}
              <details class="chat">
                <summary>{s.title || t("제목 없는 대화")}</summary>
                {#each s.messages as x, i (i)}
                  <div class="said" class:mine={x.kind === "mine"}>
                    <small>{said(x.kind)}</small>
                    <pre>{x.body}</pre>
                  </div>
                {/each}
              </details>
            {:else}
              <p class="none">{t("나눈 대화가 아직 없어요.")}</p>
            {/each}
          </section>
        {:else}
          <p class="none">{view.on ? t("아직 다른 사람이 없어요. 같은 폴더를 쓰는 사람이 나누기를 켜면 여기에 보여요.") : t("아직 아무도 나누기를 켜지 않았어요.")}</p>
        {/each}
      </div>
    {/if}

    <div class="acts end">
      <button class="btn" type="button" onclick={onclose}>{t("닫기")}</button>
    </div>
  </div>
</div>

<style>
  .veil { position: fixed; inset: 0; z-index: 40; display: grid; place-items: center; background: color-mix(in srgb, var(--text-1) 35%, transparent); }
  .box { width: min(620px, 92vw); max-height: 84vh; overflow-y: auto; display: flex; flex-direction: column; gap: 10px; background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-lg); padding: 18px 20px; word-break: keep-all; }
  h2 { margin: 0; font-size: var(--fs-section); display: flex; flex-direction: column; gap: 2px; }
  h2 small { font-size: var(--fs-small); font-weight: 400; color: var(--text-3); overflow-wrap: anywhere; }
  h3 { margin: 6px 0 0; font-size: var(--fs-small); color: var(--text-2); }
  p { margin: 0; color: var(--text-2); text-wrap: pretty; }
  .warn { color: var(--danger-text); }
  .none { font-size: var(--fs-small); color: var(--text-3); }
  .me { display: flex; flex-direction: column; gap: 6px; padding: 10px 12px; border: 1px solid var(--border); border-radius: var(--r-md); }
  .me small { color: var(--text-3); font-size: var(--fs-tiny); }
  .field { display: flex; flex-direction: column; gap: 4px; font-size: var(--fs-small); color: var(--text-2); }
  .field input { font: inherit; color: var(--text-1); background: var(--bg); border: 1px solid var(--border); border-radius: var(--r-md); padding: 7px 10px; }
  .list { display: flex; flex-direction: column; gap: 10px; }
  .member { display: flex; flex-direction: column; gap: 4px; }
  .who { display: flex; align-items: baseline; gap: 8px; flex-wrap: wrap; }
  .who small { color: var(--text-3); font-size: var(--fs-tiny); }
  .chat { border: 1px solid var(--border); border-radius: var(--r-md); padding: 6px 10px; }
  .chat summary { cursor: pointer; font-size: var(--fs-small); color: var(--text-1); }
  .said { margin-top: 6px; }
  .said small { color: var(--text-3); font-size: var(--fs-tiny); }
  .said.mine small { color: var(--primary); }
  .said pre { margin: 2px 0 0; max-height: 200px; overflow: auto; white-space: pre-wrap; overflow-wrap: anywhere; font-family: inherit; font-size: var(--fs-small); line-height: 1.55; color: var(--text-2); }
  .acts { display: flex; gap: 8px; flex-wrap: wrap; }
  .acts.end { justify-content: flex-end; }
  .btn { font-weight: 500; font-size: var(--fs-small); color: var(--text-1); background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-md); padding: 8px 12px; cursor: pointer; }
  .btn.primary { background: var(--primary); color: var(--text-on-primary); border-color: var(--primary); }
  .btn.ghost { background: none; }
  .btn:disabled { opacity: .5; cursor: default; }
</style>
