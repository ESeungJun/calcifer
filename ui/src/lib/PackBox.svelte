<script lang="ts">
  // 팀 꾸러미(이슈 143): 이 폴더 지침·스킬·연결을 zip 하나로 만들거나, 받은 꾸러미를 열어 보고 고른 것만 더한다.
  // 연결은 열쇠 값 없이 담기고, 받는 사람은 설정 › 연결에서 자기 열쇠를 채운다.
  import { api, errText, type PackChoices, type Pack } from "../app";
  import { ui } from "./store.svelte";

  let { id, onclose }: { id: string | null; onclose: () => void } = $props();
  let tab = $state<"make" | "get">("make");
  let choices = $state<PackChoices | null>(null);
  let guide = $state(false);
  let skills = $state<Record<string, boolean>>({});
  let links = $state<Record<string, boolean>>({});
  let pack = $state<Pack | null>(null);
  let takeGuide = $state(true);
  let takeSkills = $state<Record<string, boolean>>({});
  let takeLinks = $state(true);
  let busy = $state(false);

  $effect(() => {
    api.packChoices(id)
      .then((c) => {
        choices = c;
        guide = c.guide;
      })
      .catch((e) => ui.say(errText(e), true));
  });

  const pickedSkills = $derived(Object.keys(skills).filter((k) => skills[k]));
  const pickedLinks = $derived(Object.keys(links).filter((k) => links[k]));
  const anyMake = $derived(guide || pickedSkills.length > 0 || pickedLinks.length > 0);

  async function make() {
    busy = true;
    try {
      const p = await api.packMake({ id, guide, skills: pickedSkills, links: pickedLinks });
      if (p) {
        ui.say(`꾸러미를 저장했어요: ${p}`);
        onclose();
      }
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      busy = false;
    }
  }

  async function open() {
    busy = true;
    try {
      const p = await api.packOpen();
      if (p) {
        pack = p;
        takeGuide = !!p.guide && !!id;
        takeSkills = Object.fromEntries(p.skills.map((s) => [s.name, true]));
        takeLinks = p.link_names.length > 0;
      }
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      busy = false;
    }
  }

  const anyTake = $derived(!!pack && (takeGuide || takeLinks || Object.values(takeSkills).some(Boolean)));

  async function apply() {
    if (!pack) return;
    busy = true;
    try {
      const r = await api.packApply({
        id,
        guide: takeGuide && !!pack.guide,
        skills: Object.keys(takeSkills).filter((k) => takeSkills[k]),
        links: takeLinks && pack.link_names.length > 0,
      });
      const said: string[] = [];
      if (r.guide) said.push("폴더 지침");
      if (r.skills.length) said.push(`스킬 ${r.skills.join(", ")}`);
      if (r.links.length) said.push(`연결 ${r.links.join(", ")}`);
      let text = said.length ? `더했어요: ${said.join(" / ")}` : "더한 것이 없어요.";
      if (r.skipped.length) text += ` (같은 이름이 있어 건너뜀: ${r.skipped.join(", ")})`;
      if (r.links.length) text += " 연결은 설정 › 연결에서 내 열쇠를 채워 주세요.";
      ui.say(text);
      onclose();
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      busy = false;
    }
  }
</script>

<div class="veil" role="presentation" onclick={onclose}>
  <div class="box" role="dialog" aria-modal="true" aria-label="팀 꾸러미" tabindex="-1"
    onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.key === "Escape" && onclose()}>
    <h2>팀 꾸러미</h2>
    <div class="tabs" role="tablist">
      <button type="button" role="tab" aria-selected={tab === "make"} class:on={tab === "make"} onclick={() => (tab = "make")}>만들기</button>
      <button type="button" role="tab" aria-selected={tab === "get"} class:on={tab === "get"} onclick={() => (tab = "get")}>받은 꾸러미 열기</button>
    </div>

    {#if tab === "make"}
      <p>팀원에게 줄 zip 하나로 묶어요. 연결의 열쇠 값은 담지 않아요.</p>
      {#if !choices}
        <p>살펴보는 중이에요.</p>
      {:else}
        <div class="list">
          {#if choices.guide}
            <label class="f"><input type="checkbox" bind:checked={guide} />이 폴더 지침(지침·항상 지킬 것·읽기만)</label>
          {/if}
          <h3>스킬</h3>
          {#each choices.skills as s (s.name)}
            <label class="f"><input type="checkbox" bind:checked={skills[s.name]} /><span><b>{s.name}</b>{#if s.description}<small>{s.description}</small>{/if}</span></label>
          {:else}
            <p class="none">켜 둔 스킬이 없어요.</p>
          {/each}
          <h3>연결</h3>
          {#each choices.links as l (l)}
            <label class="f"><input type="checkbox" bind:checked={links[l]} />{l}</label>
          {:else}
            <p class="none">연결이 없어요.</p>
          {/each}
        </div>
      {/if}
      <div class="acts">
        <button class="btn" type="button" onclick={onclose}>닫기</button>
        <button class="btn primary" type="button" disabled={busy || !anyMake} onclick={make}>zip 으로 저장</button>
      </div>
    {:else}
      {#if !pack}
        <p>팀원에게 받은 꾸러미(zip)를 열어요. 무엇이 들었는지 먼저 보여 드리고, 고른 것만 더해요.</p>
        <div class="acts">
          <button class="btn" type="button" onclick={onclose}>닫기</button>
          <button class="btn primary" type="button" disabled={busy} onclick={open}>꾸러미 고르기</button>
        </div>
      {:else}
        <div class="list">
          {#if pack.guide}
            <label class="f"><input type="checkbox" bind:checked={takeGuide} disabled={!id} /><span><b>폴더 지침</b><small>{id ? "이 대화 폴더 지침에 더해요." : "대화를 열고 받아야 더할 수 있어요."}</small></span></label>
            <pre class="peek">{pack.guide.guide}{#each pack.guide.keep as k}{"\n"}· {k}{/each}{pack.guide.readonly ? "\n(읽기만)" : ""}</pre>
          {/if}
          {#each pack.skills as s (s.name)}
            <label class="f"><input type="checkbox" bind:checked={takeSkills[s.name]} /><span><b>스킬 {s.name}</b><small>{s.description || "설명 없음"} (파일 {s.files.length}개)</small></span></label>
            <details class="more"><summary>SKILL.md 보기</summary><pre class="peek">{s.body}</pre></details>
          {/each}
          {#if pack.link_names.length}
            <label class="f"><input type="checkbox" bind:checked={takeLinks} /><span><b>연결 {pack.link_names.join(", ")}</b><small>열쇠는 비어 있어요. 더한 뒤 내 열쇠를 채워야 켜져요.</small></span></label>
          {/if}
          {#if !pack.guide && !pack.skills.length && !pack.link_names.length}<p class="none">빈 꾸러미예요.</p>{/if}
        </div>
        <div class="acts">
          <button class="btn" type="button" onclick={onclose}>닫기</button>
          <button class="btn primary" type="button" disabled={busy || !anyTake} onclick={apply}>고른 것 더하기</button>
        </div>
      {/if}
    {/if}
  </div>
</div>

<style>
  .veil { position: fixed; inset: 0; z-index: 40; display: grid; place-items: center; background: color-mix(in srgb, var(--text-1) 35%, transparent); }
  .box { width: min(600px, 92vw); max-height: 82vh; display: flex; flex-direction: column; gap: 10px; background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-lg); padding: 18px 20px; word-break: keep-all; }
  h2 { margin: 0; font-size: var(--fs-section); }
  h3 { margin: 8px 0 2px; font-size: var(--fs-small); color: var(--text-2); }
  p { margin: 0; color: var(--text-2); text-wrap: pretty; }
  .none { font-size: var(--fs-small); color: var(--text-3); }
  .tabs { display: flex; gap: 4px; }
  .tabs button { font-size: var(--fs-small); color: var(--text-2); background: none; border: 1px solid var(--border); border-radius: var(--r-md); padding: 5px 10px; cursor: pointer; }
  .tabs button.on { color: var(--text-1); border-color: var(--primary); font-weight: 600; }
  .list { overflow-y: auto; display: flex; flex-direction: column; gap: 4px; }
  .f { display: flex; gap: 8px; align-items: flex-start; cursor: pointer; padding: 3px 0; }
  .f span { display: flex; flex-direction: column; min-width: 0; }
  .f small { color: var(--text-3); font-size: var(--fs-tiny); }
  .peek { margin: 0 0 4px 24px; max-height: 160px; overflow: auto; white-space: pre-wrap; overflow-wrap: anywhere; background: var(--bg); border-radius: var(--r-md); padding: 8px 10px; font: var(--fs-tiny)/1.5 "SF Mono", Menlo, Consolas, monospace; color: var(--text-2); }
  .more { margin-left: 24px; font-size: var(--fs-tiny); color: var(--text-3); }
  .more .peek { margin-left: 0; }
  .acts { display: flex; justify-content: flex-end; gap: 8px; margin-top: 4px; }
  .btn { font-weight: 500; font-size: var(--fs-small); color: var(--text-1); background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-md); padding: 8px 12px; cursor: pointer; }
  .btn.primary { background: var(--primary); color: var(--text-on-primary); border-color: var(--primary); }
  .btn:disabled { opacity: .5; cursor: default; }
</style>
