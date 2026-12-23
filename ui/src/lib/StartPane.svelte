<script lang="ts">
  // 새 대화(F1, 이슈 483 B안): 하고 싶은 일을 먼저 적고, 일할 폴더는 입력창 안에서 고른다.
  // 보내는 순간 그 폴더의 대화를 만들고 적은 글을 이어서 보낸다(ui.startIn).
  import { api, errText, type SendMeta } from "../app";
  import { t } from "../i18n/index.svelte";
  import Caret from "./Caret.svelte";
  import Composer from "./Composer.svelte";
  import Examples from "./Examples.svelte";
  import { onFileDrop } from "./filedrop";
  import Icon from "./Icon.svelte";
  import Privacy from "./Privacy.svelte";
  import { outside, popSide, type Side } from "./popside";
  import { START, ui } from "./store.svelte";

  /** 보내기를 누른 순간의 것. 폴더를 고르는 사이 '기록 남기지 않기'가 바뀌어도 그때 값으로 보낸다 */
  type Held = { text: string; files: string[]; meta: SendMeta; secret: boolean };

  let composer = $state<ReturnType<typeof Composer>>();
  let chip = $state<HTMLButtonElement>();
  let menu = $state<HTMLElement>();
  /** 폴더 목록이 열렸는지와 펼칠 쪽 */
  let picking = $state<Side | null>(null);
  /** 폴더를 고르지 않고 보내서 물어보는 중: 고르면 이어서 보낸다 */
  let held = $state<Held | null>(null);
  let naming = $state(false);
  let name = $state("");
  let busy = $state(false);

  // ＋ 메뉴의 '기록 남기지 않는 대화'로 열면 켜진 채로 시작한다(이슈 432)
  const secret = $derived(ui.startSecret);
  const folder = $derived(ui.startFolder);
  const recent = $derived([...new Map(ui.rows.filter((r) => !r.origin).map((r) => [r.folder, r.folder_name])).entries()].slice(0, 5));
  const base = (p: string) => p.split(/[\\/]/).filter(Boolean).pop() ?? p;
  const folderName = $derived(folder ? (ui.rows.find((r) => r.folder === folder)?.folder_name ?? base(folder)) : "");
  /** 폴더가 들어 있는 곳의 이름: 이름이 같은 폴더를 가른다 */
  const home = (p: string) => p.split(/[\\/]/).filter(Boolean).slice(-2, -1)[0] ?? "";

  $effect(() => onFileDrop((paths) => composer?.add(paths)));

  /** `ask` 면 목록 상자에 포커스를 둔다: 보내려고 누른 Enter 가 이어져 첫 폴더로 바로 보내지지 않게 */
  function open(ask = false) {
    picking = popSide(chip, 340);
    naming = false;
    queueMicrotask(() => (ask ? menu : menu?.querySelector<HTMLElement>("button"))?.focus());
  }
  function shut(back = true) {
    picking = null;
    held = null;
    naming = false;
    if (back) chip?.focus();
  }

  async function use(path: string) {
    ui.startFolder = path;
    const h = held;
    picking = null;
    held = null;
    naming = false;
    if (h) await go(path, h);
    else composer?.focus();
  }

  async function browse() {
    const h = held; // 고르는 창이 떠 있는 동안 목록이 닫혀도 보내려던 글을 잃지 않게
    busy = true;
    try {
      const f = await api.pickFolder();
      if (f) {
        await api.checkFolder(f); // 쓸 수 없는 폴더(홈 전체 등)는 보낸 뒤가 아니라 여기서 알린다
        held = h;
        await use(f);
      }
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      busy = false;
    }
  }

  async function make() {
    const n = name.trim();
    if (!n || busy) return;
    busy = true;
    try {
      await use(await api.makeFolder(n));
      name = "";
    } catch (e) {
      ui.say(errText(e), true);
    } finally {
      busy = false;
    }
  }

  let going = false;
  async function go(path: string, { secret, ...h }: Held): Promise<boolean> {
    if (going) return false; // 두 번 눌러 대화가 둘 생기지 않게
    going = true;
    try {
      return !!(await ui.startIn(path, secret, h));
    } finally {
      going = false;
    }
  }

  async function send(text: string, files: string[], meta: SendMeta) {
    const h = { text, files, meta, secret };
    if (folder) return go(folder, h);
    open(true);
    held = h;
    return false; // 폴더를 고를 때까지 적은 글을 그대로 둔다
  }

  function key(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      shut();
      return;
    }
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    if ((e.target as HTMLElement).tagName === "INPUT") return;
    e.preventDefault();
    const all = [...(menu?.querySelectorAll<HTMLElement>("button") ?? [])];
    const at = all.indexOf(document.activeElement as HTMLElement);
    const to = e.key === "ArrowDown" ? at + 1 : at < 0 ? -1 : at - 1;
    all[(to + all.length) % all.length]?.focus();
  }

  /** 키보드로 목록을 벗어나면 닫는다. 누른 단추가 사라져 포커스만 풀린 것(relatedTarget 없음)은 벗어난 것이 아니다 */
  function leave(e: FocusEvent) {
    const to = e.relatedTarget;
    if (picking && !busy && to instanceof Node && !(e.currentTarget as HTMLElement).contains(to)) shut(false);
  }
</script>

<svelte:window onclick={(e) => { if (picking && !busy && outside(e, ".where, .send")) shut(false); }} />

<section class="start" aria-label={t("새 대화")}>
  <div class="inner">
    <header>
      <h1>{t("무엇을 해 볼까요?")}</h1>
      <p>{ui.prefs.confirm === "trust" ? t("평소 말로 적어 주세요. 파일은 바로 바꾸고, 끝난 뒤 되돌릴 수 있어요.") : t("평소 말로 적어 주세요. 바꾸기 전에 계획을 먼저 보여 드려요.")}</p>
    </header>
    {#if secret}
      <div class="secret" role="note">
        <Icon name="lock" size={16} />
        <span><b>{t("기록 남기지 않는 대화")}</b> {t("저장하지 않고 기억에도 쓰지 않아요. 탭을 닫거나 앱을 끄면 사라져요.")}</span>
        <button class="link" type="button" onclick={() => (ui.startSecret = false)}>{t("끄기")}</button>
      </div>
    {/if}
    <div>
      {#key ui.startKey}
      <Composer bind:this={composer} id={START} start busy={false} draft={ui.startText} attaching={ui.startFiles} hint={t("예: 카페 메뉴판 페이지를 만들어 줘")}
        onsend={send} onstop={() => {}}>
        {#snippet lead()}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <span class="where" onkeydown={(e) => picking && key(e)} onfocusout={leave}>
            <button bind:this={chip} class="btn chip" type="button" aria-haspopup="dialog" aria-expanded={!!picking} title={folder ?? t("AI 는 고른 폴더 안에서만 읽고 써요.")}
              aria-label={folder ? t("일할 폴더: {name}", { name: folderName }) : undefined} onclick={() => (picking ? shut() : open())}>
              <Icon name="folder" size={15} /><span class="nm">{folder ? folderName : t("폴더 고르기")}</span><Caret open />
            </button>
            {#if picking}
              <div bind:this={menu} class="menu" class:down={picking.down} style:max-height="{picking.max}px" role="dialog" tabindex="-1" aria-label={t("일할 폴더 고르기")}>
                <div class="ask"><b>{held ? t("어느 폴더에서 할까요?") : t("일할 폴더")}</b><span>{t("AI 는 고른 폴더 안에서만 읽고 써요.")}</span></div>
                {#each recent as [path, label] (path)}
                  <button type="button" class="row" title={path} aria-current={path === folder || undefined} onclick={() => use(path)}>
                    <Icon name="folder" size={15} /><span class="nm">{label}</span><small>{home(path)}</small>{#if path === folder}<Icon name="check" size={14} />{/if}
                  </button>
                {/each}
                {#if recent.length}<hr />{/if}
                <button type="button" class="row" disabled={busy} onclick={browse}><Icon name="folderOpen" size={15} /><span class="nm">{t("컴퓨터에서 고르기")}</span></button>
                {#if naming}
                  <form onsubmit={(e) => { e.preventDefault(); void make(); }}>
                    <!-- svelte-ignore a11y_autofocus -->
                    <input bind:value={name} placeholder={t("폴더 이름 (예: 가게 홈페이지)")} maxlength="40" autofocus aria-label={t("새 폴더 이름")} />
                    <button class="btn primary" type="submit" disabled={busy || !name.trim()}>{t("만들기")}</button>
                    <small>{t("문서 폴더 안 Calcifer 폴더에 만들어요.")}</small>
                  </form>
                {:else}
                  <button type="button" class="row" onclick={() => (naming = true)}><Icon name="plus" size={15} /><span class="nm">{t("새 폴더 만들기")}</span></button>
                {/if}
              </div>
            {/if}
          </span>
        {/snippet}
      </Composer>
      {/key}
    </div>
    <div>
      <Examples onpick={(text) => composer?.fill(text)} />
      <Privacy {secret} />
    </div>
  </div>
</section>

<style>
  .start { flex: 1; min-height: 0; overflow-y: auto; display: flex; padding: 24px 28px; }
  .inner { --gutter: 0px; margin: auto; width: min(680px, 100%); display: flex; flex-direction: column; gap: 20px; }
  header { text-align: center; word-break: keep-all; }
  h1 { margin: 0; font-size: var(--fs-title); line-height: 1.3; letter-spacing: -.02em; text-wrap: balance; }
  p { margin: 6px 0 0; color: var(--text-2); text-wrap: pretty; }
  .secret { display: flex; align-items: flex-start; gap: 10px; padding: 10px 14px; border-radius: var(--r-md); background: var(--surface-hover); color: var(--text-2); font-size: var(--fs-small); word-break: keep-all; }
  .secret > :global(svg) { flex: none; margin-top: 2px; }
  .secret span { flex: 1; min-width: 0; text-wrap: pretty; }
  .secret b { color: var(--text-1); }
  .secret .link { flex: none; margin-block: -3px; }
  .where { position: relative; min-width: 0; }
  .chip {
    display: inline-flex; align-items: center; gap: 6px; max-width: 260px;
  }
  .chip :global(svg) { flex: none; color: var(--text-2); }
  .nm { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .menu {
    position: absolute; left: 0; bottom: calc(100% + 6px); z-index: 7; width: min(320px, 80vw); overflow-y: auto; padding: 5px;
    border: 1px solid var(--border); border-radius: var(--r-lg); background: var(--surface); box-shadow: var(--shadow-pop);
  }
  .menu:focus { outline: none; }
  .menu.down { bottom: auto; top: calc(100% + 6px); }
  .ask { display: flex; flex-direction: column; gap: 1px; padding: 7px 10px 8px; font-size: var(--fs-small); word-break: keep-all; }
  .ask span { color: var(--text-3); }
  .row {
    display: flex; align-items: center; gap: 9px; width: 100%; min-height: 34px; padding: 5px 10px; border: 0; border-radius: var(--r-sm); background: none;
    color: var(--text-1); font-size: var(--fs-small); text-align: left; cursor: pointer;
  }
  .row:hover, .row:focus-visible { background: var(--surface-hover); }
  .row[aria-current] { background: var(--surface-selected); font-weight: 600; }
  .row :global(svg) { flex: none; color: var(--text-3); }
  .row .nm { flex: 1; }
  .row small { flex: none; max-width: 40%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--text-3); font-size: var(--fs-small); }
  hr { height: 1px; margin: 5px 6px; border: 0; background: var(--border); }
  form { display: flex; flex-wrap: wrap; gap: 6px; padding: 6px 6px 4px; }
  form input { flex: 1 1 140px; }
  form small { width: 100%; padding: 0 4px; color: var(--text-3); font-size: var(--fs-small); }
</style>
