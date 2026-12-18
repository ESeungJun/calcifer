<script lang="ts">
  import More from "./More.svelte";
  import { t } from "../i18n/index.svelte";
  // 이 폴더 지침(이슈 137): 지침·항상 지킬 것·늘 참고할 파일·기억 범위.
  // 값은 앱 데이터 폴더(folders.json)에 두고, 이 폴더에서 보내는 새 요청부터 모든 단계 앞에 붙는다.
  // 미리 보기는 엔진이 저장 없이 만든 글을 그대로 보여 준다(실제로 붙는 글과 같게).
  import { tick } from "svelte";
  import { api, errText, type Candidate, type FolderGuide } from "../app";
  import { ui } from "./store.svelte";

  let { id, onclose }: { id: string; onclose: () => void } = $props();

  const GUIDE_MAX = 2000;
  const KEEP_MAX = 10;
  const KEEP_CHARS = 120;
  const REFS_MAX = 10;
  const LIST_MAX = 200;

  // 닫으면 연 단추로 포커스를 돌려준다
  const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  let box = $state<HTMLDivElement>();
  let first = $state<HTMLTextAreaElement>();
  let search = $state<HTMLInputElement>();

  let name = $state("");
  let guide = $state("");
  let keep = $state("");
  let refs = $state<string[]>([]);
  let missing = $state<string[]>([]);
  let own = $state(false);
  let readonly = $state(false);
  let memoryOn = $state(true);
  let loaded = $state(false);
  let saved = $state("");
  let busy = $state(false);
  let picking = $state(false);
  let list = $state<{ files: Candidate[]; cut: boolean } | null>(null);
  let filter = $state("");
  let preview = $state("");
  let previewErr = $state("");

  /** 엔진 folders::clean 과 같은 목록 기호 떼기(뒤에 빈칸이 있을 때만) */
  const bullet = (l: string) => l.trim().replace(/^[-*•] /, "").trim();
  const keepLines = $derived(keep.split("\n").map(bullet).filter(Boolean));
  const next = $derived<FolderGuide>({ guide, keep: keepLines, refs, own_memory: own, readonly });
  const snap = $derived(JSON.stringify(next));
  const dirty = $derived(loaded && snap !== saved);

  const guideLen = $derived([...guide.trim()].length);
  const guideOver = $derived(guideLen > GUIDE_MAX);
  const keepOver = $derived(
    keepLines.length > KEEP_MAX ? t("{n}줄까지 적을 수 있어요.", { n: KEEP_MAX }) : keepLines.some((k) => [...k].length > KEEP_CHARS) ? t("한 줄에 {n}자까지 적을 수 있어요.", { n: KEEP_CHARS }) : "",
  );

  $effect(() => {
    api.folderGuide(id)
      .then(async (v) => {
        name = v.folder_name;
        guide = v.guide.guide;
        keep = v.guide.keep.join("\n");
        refs = v.guide.refs;
        missing = v.missing;
        own = v.guide.own_memory;
        readonly = !!v.guide.readonly;
        preview = v.preview;
        loaded = true;
        await tick();
        saved = snap;
        first?.focus();
      })
      .catch((e) => {
        ui.say(errText(e), true);
        finish();
      });
    api.memory().then((m) => (memoryOn = m.on)).catch(() => {});
  });

  // 고칠 때마다 엔진에 미리 보기를 물어본다(잠깐 멈췄을 때만)
  $effect(() => {
    if (!loaded || guideOver || keepOver) return;
    const g = next;
    const timer = setTimeout(() => {
      api.folderGuidePreview(id, g)
        .then((p) => ((preview = p), (previewErr = "")))
        .catch((e) => (previewErr = errText(e)));
    }, 250);
    return () => clearTimeout(timer);
  });

  function finish() {
    onclose();
    opener?.focus();
  }

  async function close() {
    if (busy) return;
    if (dirty && !(await ui.ask(t("수정한 내용을 저장하지 않고 닫을까요?"), t("닫기"), t("계속 쓰기")))) {
      first?.focus();
      return;
    }
    finish();
  }

  async function openPicker() {
    picking = true;
    await tick();
    search?.focus();
    if (list) return;
    try {
      const c = await api.shareList(id);
      list = { files: c.files.filter((f) => !f.secret), cut: c.cut };
    } catch (e) {
      ui.say(errText(e), true);
      picking = false;
    }
  }

  const matched = $derived((list?.files ?? []).filter((f) => !refs.includes(f.rel) && f.rel.toLowerCase().includes(filter.trim().toLowerCase())));
  const shown = $derived(matched.slice(0, LIST_MAX));

  async function pick(rel: string) {
    refs = [...refs, rel];
    await tick();
    search?.focus(); // 고른 단추가 목록에서 빠져도 포커스를 잃지 않게
  }

  async function save() {
    if (guideOver || keepOver) return;
    busy = true;
    const dropped = refs.filter((r) => missing.includes(r)).length;
    try {
      const v = await api.setFolderGuide(id, next);
      const empty = !v.preview && !v.guide.own_memory && !v.guide.readonly;
      ui.say(
        empty
          ? t("'{name}' 폴더 지침을 비웠어요.", { name })
          : dropped
            ? t("'{name}' 폴더 지침을 저장했어요. 새 요청부터 써요. 없어진 파일 {n}개는 제외했어요.", { name, n: dropped })
            : t("'{name}' 폴더 지침을 저장했어요. 새 요청부터 써요.", { name }),
      );
      finish();
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      busy = false;
    }
  }

  // 바깥 막은 누르기와 떼기가 둘 다 막 위일 때만 닫는다(칸에서 글을 끌어 고르다 밖에서 떼도 닫히지 않게)
  let downOnVeil = false;

  function onkey(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      if (picking) picking = false;
      else void close();
      return;
    }
    if (e.key !== "Tab" || !box) return;
    // Tab 이 창 안에서만 돈다
    const all = [...box.querySelectorAll<HTMLElement>("button:not(:disabled), textarea, input:not(:disabled), summary")];
    if (!all.length) return;
    const [a, z] = [all[0], all[all.length - 1]];
    if (e.shiftKey && document.activeElement === a) {
      e.preventDefault();
      z.focus();
    } else if (!e.shiftKey && document.activeElement === z) {
      e.preventDefault();
      a.focus();
    }
  }
</script>

<!-- 포커스가 창 밖(연 단추 등)에 있어도 Esc·Tab 이 먹게. 확인 창이 떠 있으면 그쪽이 받는다 -->
<svelte:window onkeydown={(e) => { if (box && !ui.asking && !box.contains(document.activeElement)) onkey(e); }} />

<div class="veil" role="presentation"
  onmousedown={(e) => (downOnVeil = e.target === e.currentTarget)}
  onclick={(e) => { if (downOnVeil && e.target === e.currentTarget) void close(); }}>
  <div class="box" bind:this={box} role="dialog" aria-modal="true" aria-label={t("폴더 지침")} tabindex="-1" onkeydown={onkey}>
    <h2>{t("폴더 지침")}</h2>
    {#if !loaded}
      <p>{t("불러오는 중이에요.")}</p>
    {:else}
      <p><More text={t("'{name}' 폴더에서 보내는 요청마다 AI 에게 먼저 전해요. 이 컴퓨터에만 저장하고, 새 요청부터 써요.", { name })} /></p>
      <div class="body">
        <label class="field">
          <b>{t("하는 일과 원하는 방식")}</b>
          <span class="sub">{t("자유롭게 적어 주세요.")}</span>
          <textarea bind:this={first} rows="3" class:bad={guideOver} bind:value={guide} placeholder={t("예: 동네 카페 홍보 자료를 만드는 폴더예요. 손님에게 보내는 글은 존댓말로 써 주세요.")}></textarea>
          {#if guideLen >= GUIDE_MAX - 200}
            <span class="count" class:over={guideOver}>{guideOver ? t("{len}/{max}자. 넘친 만큼 줄여 주세요.", { len: guideLen.toLocaleString(), max: GUIDE_MAX.toLocaleString() }) : t("{len}/{max}자", { len: guideLen.toLocaleString(), max: GUIDE_MAX.toLocaleString() })}</span>
          {/if}
        </label>
        <label class="field">
          <b>{t("항상 지킬 것")}</b>
          <span class="sub">{t("한 줄에 하나씩, {n}줄까지 적어요.", { n: KEEP_MAX })}</span>
          <textarea rows="3" class:bad={!!keepOver} bind:value={keep} placeholder={t("예: 가격은 원 단위로\n예: 이모지는 쓰지 않기")}></textarea>
          <span class="count" class:over={!!keepOver}>{keepOver ? t("{len}/{max}줄. {why}", { len: keepLines.length, max: KEEP_MAX, why: keepOver }) : t("{len}/{max}줄", { len: keepLines.length, max: KEEP_MAX })}</span>
        </label>
        <div class="field">
          <b>{t("늘 참고할 파일")}</b>
          <span class="sub"><More text={t("일과 관련 있으면 AI 가 먼저 읽어요. {n}개까지 고를 수 있고, 비밀값이 보이는 파일은 고를 수 없어요.", { n: REFS_MAX })} /></span>
          {#if refs.length}
            <ul class="refs">
              {#each refs as r (r)}
                <li>
                  <span class="path">{r}</span>
                  {#if missing.includes(r)}<span class="gone">{t("지금 없어요")}</span>{/if}
                  <button class="link" type="button" aria-label={t("{path} 제외", { path: r })} onclick={() => (refs = refs.filter((x) => x !== r))}>{t("제외")}</button>
                </li>
              {/each}
            </ul>
          {/if}
          {#if picking}
            <div class="picker">
              <input bind:this={search} type="search" placeholder={t("파일 이름으로 찾기")} bind:value={filter} aria-label={t("파일 이름으로 찾기")} />
              {#if !list}
                <p>{t("폴더를 살펴보는 중이에요.")}</p>
              {:else if !shown.length}
                <p>{filter.trim() ? t("'{q}'에 맞는 파일이 없어요.", { q: filter.trim() }) : t("폴더에 고를 파일이 없어요.")}</p>
              {:else}
                {#if list.cut || matched.length > LIST_MAX}<p class="sub">{t("파일이 많아 앞부분만 보여요. 이름으로 찾아 주세요.")}</p>{/if}
                <div class="list">
                  {#each shown as f (f.rel)}
                    <button type="button" class="pick" disabled={refs.length >= REFS_MAX} onclick={() => pick(f.rel)}>{f.rel}</button>
                  {/each}
                </div>
              {/if}
              {#if refs.length >= REFS_MAX}<p class="sub">{t("{n}개를 다 골랐어요. 더 넣으려면 하나를 빼 주세요.", { n: REFS_MAX })}</p>{/if}
              <button class="link" type="button" onclick={() => (picking = false)}>{t("다 골랐어요")}</button>
            </div>
          {:else if refs.length < REFS_MAX}
            <button class="btn small" type="button" onclick={openPicker}>{t("＋ 파일 고르기")}</button>
          {:else}
            <p class="sub">{t("{n}개를 다 골랐어요. 더 넣으려면 하나를 빼 주세요.", { n: REFS_MAX })}</p>
          {/if}
        </div>
        <label class="opt check">
          <input type="checkbox" bind:checked={readonly} /> <b>{t("읽기만 하기")}</b>
          <span class="sub">{t("AI 가 파일을 바꾸지 않고 답만 해요. AI 가 바꾸자고 해도 Calcifer 가 막아요.")}</span>
        </label>
        <fieldset class="field" disabled={!memoryOn}>
          <legend><b>{t("기억 범위")}</b></legend>
          {#if !memoryOn}<p class="sub">{t("설정에서 기억이 꺼져 있어서 지금은 쓰지 않아요.")}</p>{/if}
          <label class="opt"><input type="radio" name="scope" checked={!own} onchange={() => (own = false)} /> {t("모든 폴더 기억 함께 쓰기")}<span class="sub">{t("설정 › 기억의 취향을 이 폴더에도 함께 써요.")}</span></label>
          <label class="opt"><input type="radio" name="scope" checked={own} onchange={() => (own = true)} /> {t("이 폴더 기억만 따로")}<span class="sub">{t("설정 › 기억의 공통 취향은 붙이지 않고, 이 폴더에서 배운 것만 써요.")}</span></label>
        </fieldset>
        <details class="preview">
          <summary>{t("AI 에게 이렇게 전해요")}</summary>
          {#if previewErr}<p class="err">{previewErr}</p>{:else if preview}<pre>{preview}</pre>{:else}<p>{t("적은 것이 없어서 아무것도 붙이지 않아요.")}</p>{/if}
        </details>
      </div>
      <div class="acts">
        <button class="btn" type="button" onclick={close}>{t("취소")}</button>
        <button class="btn primary" type="button" disabled={busy || guideOver || !!keepOver} onclick={save}>{t("저장")}</button>
      </div>
    {/if}
  </div>
</div>

<style>
  .veil { position: fixed; inset: 0; z-index: 40; display: grid; place-items: center; background: color-mix(in srgb, var(--text-1) 35%, transparent); }
  .box { width: min(620px, 92vw); max-height: 86vh; display: flex; flex-direction: column; gap: 10px; background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-lg); padding: 18px 20px; }
  h2 { margin: 0; font-size: var(--fs-section); }
  p { margin: 0; color: var(--text-2); text-wrap: pretty; word-break: keep-all; overflow-wrap: anywhere; }
  p.err { color: var(--danger-text); }
  /* 내용이 길어 스크롤될 때 위아래 끝이 보이도록 구분선을 둔다 */
  .body { overflow-y: auto; display: flex; flex-direction: column; gap: 16px; padding: 10px 4px 10px 0; border-block: 1px solid var(--border); }
  .field { display: flex; flex-direction: column; gap: 4px; border: 0; padding: 0; margin: 0; min-width: 0; }
  .field b { font-weight: 600; }
  .sub { color: var(--text-3); font-size: var(--fs-small); word-break: keep-all; }
  .count { color: var(--text-3); font-size: var(--fs-small); align-self: flex-end; }
  .count.over { color: var(--danger-text); }
  textarea, input[type="search"] {
    font: inherit; color: var(--text-1); background: var(--bg); border: 1px solid var(--border); border-radius: var(--r-md);
    padding: 8px 10px; resize: vertical; margin-top: 2px;
  }
  textarea.bad { border-color: var(--danger); }
  textarea:focus-visible, input:focus-visible { outline: 2px solid var(--focus); outline-offset: 1px; }
  .refs { list-style: none; margin: 4px 0 0; padding: 0; display: flex; flex-direction: column; gap: 4px; }
  .refs li { display: flex; gap: 10px; align-items: baseline; }
  .path { flex: 1; min-width: 5em; overflow-wrap: anywhere; font-size: var(--fs-small); }
  .gone { font-size: var(--fs-small); color: var(--danger-text); background: var(--danger-soft); border-radius: var(--r-xs); padding: 0 6px; white-space: nowrap; }
  .picker { display: flex; flex-direction: column; gap: 6px; border: 1px solid var(--border); border-radius: var(--r-md); padding: 8px 10px; margin-top: 4px; }
  .list { max-height: 180px; overflow-y: auto; display: flex; flex-direction: column; }
  .pick { text-align: left; background: none; border: 0; padding: 4px 6px; border-radius: var(--r-xs); cursor: pointer; color: var(--text-1); font-size: var(--fs-small); overflow-wrap: anywhere; }
  .pick:hover:not(:disabled) { background: var(--surface-hover); }
  .opt { display: flex; flex-wrap: wrap; align-items: baseline; gap: 6px; cursor: pointer; padding: 3px 0; }
  .opt input { accent-color: var(--accent); }
  .opt.check b { font-weight: 600; }
  .opt .sub { flex-basis: 100%; padding-left: 22px; }
  fieldset:disabled .opt { opacity: .5; cursor: default; }
  .preview summary { cursor: pointer; color: var(--text-2); font-size: var(--fs-small); }
  .preview pre { white-space: pre-wrap; word-break: keep-all; overflow-wrap: anywhere; font-family: inherit; font-size: var(--fs-small); line-height: 1.5; background: var(--bg); border: 1px solid var(--border); border-radius: var(--r-md); padding: 8px 10px; margin: 6px 0 0; color: var(--text-2); }
  .link { background: none; border: 0; padding: 0; color: var(--accent-text); cursor: pointer; font-size: var(--fs-small); align-self: flex-start; }
  .acts { display: flex; justify-content: flex-end; gap: 8px; margin-top: 4px; }
  .btn { font-weight: 500; font-size: var(--fs-small); color: var(--text-1); background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-md); padding: 8px 12px; cursor: pointer; }
  .btn.small { align-self: flex-start; padding: 5px 10px; margin-top: 4px; }
  .btn.primary { background: var(--primary); color: var(--text-on-primary); border-color: var(--primary); }
  .btn:disabled { opacity: .5; cursor: default; }
</style>
