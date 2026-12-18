<script lang="ts">
  import { t, tk } from "../i18n/index.svelte";
  // 작업 공간의 바뀐 것을 원래 폴더에 넣기(이슈 144). 그사이 원래 폴더에서도 바뀐 파일은 '겹친 파일'로 골라요.
  import { api, errText, type SpacePlan } from "../app";
  import { ui } from "./store.svelte";

  let { id, onclose }: { id: string; onclose: () => void } = $props();
  let plan = $state<SpacePlan | null>(null);
  let mine = $state<string[]>([]);
  let busy = $state(false);
  let asking = $state(false);

  const KIND = { added: tk("새 파일"), modified: tk("수정한 파일"), removed: tk("지운 파일") } as const;
  const conflicts = $derived(plan?.files.filter((f) => f.conflict) ?? []);
  const plain = $derived(plan?.files.filter((f) => !f.conflict) ?? []);

  $effect(() => {
    api.workspacePlan(id).then((p) => (plan = p)).catch((e) => ui.say(errText(e), true));
  });

  async function apply() {
    busy = true;
    try {
      const r = await api.workspaceApply(id, mine);
      const parts = [
        r.written && t("{n}개 넣음", { n: r.written }),
        r.removed && t("{n}개 지움", { n: r.removed }),
        r.skipped && t("{n}개 건너뜀", { n: r.skipped }),
      ].filter(Boolean);
      const name = String(plan?.origin_name);
      ui.say(
        parts.length
          ? t("원래 폴더 '{name}'에 {parts}. 덮어쓴 원래 파일은 작업 공간에 보관해 두었어요.", { name, parts: parts.join(", ") })
          : t("원래 폴더 '{name}'에 바뀐 것 없음. 덮어쓴 원래 파일은 작업 공간에 보관해 두었어요.", { name }),
      );
      plan = await api.workspacePlan(id);
      mine = [];
    } catch (err) {
      ui.say(errText(err), true);
    } finally {
      busy = false;
    }
  }

  async function discard() {
    busy = true;
    try {
      await api.workspaceDiscard(id);
      ui.close(id);
      await ui.refresh();
      ui.say(t("작업 공간과 그 대화를 지웠어요. 원래 폴더는 그대로예요."));
      onclose();
    } catch (err) {
      ui.say(errText(err), true);
    } finally {
      busy = false;
    }
  }
</script>

<div class="veil" role="presentation" onclick={() => !busy && onclose()}>
  <div class="box" role="dialog" aria-modal="true" aria-label={t("원래 폴더에 넣기")} tabindex="-1"
    onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.key === "Escape" && !busy && onclose()}>
    <h2>{t("원래 폴더에 넣기")}</h2>
    {#if !plan}
      <p>{t("바뀐 파일을 살펴보는 중이에요…")}</p>
    {:else if !plan.files.length}
      <p>{t("이 작업 공간에서 바뀐 파일이 없어요. 원래 폴더 '{name}'와 같아요.", { name: plan.origin_name })}</p>
    {:else}
      <p>{t("이 안에서 바뀐 파일 {n}개를 원래 폴더 '{name}'에 넣어요. 덮어쓰거나 지울 원래 파일은 먼저 보관해 둬요.", { n: plan.files.length, name: plan.origin_name })}</p>
      {#if conflicts.length}
        <div class="group">
          <h3>{t("겹친 파일 {n}개", { n: conflicts.length })}</h3>
          <p class="sub">{t("작업 공간을 만든 뒤 원래 폴더에서도 바뀐 파일이에요. 이 안의 것으로 넣을 파일만 골라 주세요. 고르지 않으면 원래 폴더 것을 둬요.")}</p>
          {#each conflicts as f (f.path)}
            <label class="file"><input type="checkbox" value={f.path} bind:group={mine} /> <span class="path">{f.path}</span> <small>({t(KIND[f.kind])})</small></label>
          {/each}
        </div>
      {/if}
      {#if plain.length}
        <div class="group">
          <h3>{t("그대로 넣을 파일 {n}개", { n: plain.length })}</h3>
          {#each plain as f (f.path)}
            <div class="file"><span class="path">{f.path}</span> <small>({t(KIND[f.kind])})</small></div>
          {/each}
        </div>
      {/if}
    {/if}
    <div class="acts">
      {#if asking}
        <span class="ask">{t("이 안의 대화와 사본을 지울까요? 원래 폴더는 그대로예요.")}</span>
        <button class="btn" type="button" onclick={() => (asking = false)} disabled={busy}>{t("아니요")}</button>
        <button class="btn danger" type="button" onclick={discard} disabled={busy}>{t("지우기")}</button>
      {:else}
        <button class="btn" type="button" onclick={() => (asking = true)} disabled={busy}>{t("이 안 버리기")}</button>
        <span class="gap"></span>
        <button class="btn" type="button" onclick={onclose} disabled={busy}>{t("닫기")}</button>
        <button class="btn primary" type="button" onclick={apply} disabled={busy || !plan?.files.length}>{t("원래 폴더에 넣기")}</button>
      {/if}
    </div>
  </div>
</div>

<style>
  .veil { position: fixed; inset: 0; z-index: 40; display: grid; place-items: center; background: color-mix(in srgb, var(--text-1) 35%, transparent); }
  .box { width: min(600px, 92vw); max-height: 82vh; overflow-y: auto; display: flex; flex-direction: column; gap: 10px; background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-lg); padding: 18px 20px; word-break: keep-all; }
  h2 { margin: 0; font-size: var(--fs-section); }
  h3 { margin: 0; font-size: var(--fs-body); }
  p { margin: 0; color: var(--text-2); text-wrap: pretty; }
  .sub { font-size: var(--fs-small); color: var(--text-3); }
  .group { display: flex; flex-direction: column; gap: 4px; border: 1px solid var(--border); border-radius: var(--r-md); padding: 8px 10px; }
  .file { display: flex; gap: 6px; align-items: baseline; font-size: var(--fs-small); }
  .path { overflow-wrap: anywhere; min-width: 5em; }
  .file small { color: var(--text-3); flex: none; }
  .acts { display: flex; justify-content: flex-end; align-items: center; gap: 8px; flex-wrap: wrap; }
  .gap { flex: 1; }
  .ask { flex: 1; min-width: 12em; color: var(--text-2); font-size: var(--fs-small); }
  .btn { font-weight: 500; font-size: var(--fs-small); color: var(--text-1); background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-md); padding: 7px 11px; cursor: pointer; flex: none; }
  .btn.primary { background: var(--primary); color: var(--text-on-primary); border-color: var(--primary); }
  .btn.danger { color: var(--danger); }
  .btn:disabled { opacity: .5; cursor: default; }
</style>
