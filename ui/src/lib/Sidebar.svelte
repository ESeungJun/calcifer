<script lang="ts">
  import { untrack } from "svelte";
  import Caret from "./Caret.svelte";
  // 왼쪽: 새 대화, 대화 검색, 프로젝트(폴더) 묶음(상태 아이콘, #96), 아래쪽 설정.
  // 설정 탭을 보면 이 패널 자체가 설정 메뉴로 바뀐다(#103 작업 중 요청).
  import logo from "../assets/calcifer.svg";
  import { t } from "../i18n/index.svelte";
  import { api, errText, shownStatus, type Hit, type Row, type Status } from "../app";
  import StatusIcon from "./StatusIcon.svelte";
  import Icon from "./Icon.svelte";
  import { toMenuButton } from "./modal";
  import UsageBar from "./UsageBar.svelte";
  import ServiceIcon, { serviceOf } from "./ServiceIcon.svelte";
  import { rowLine } from "./rowline";
  import { ago } from "./time";
  import { folderTree, tildePath, type Folder } from "./foldertree";
  import { copyText } from "./clipboard";
  import { SETTINGS, SETTINGS_PAGES, homeOf, ui } from "./store.svelte";

  let query = $state("");
  // 내용 검색(#120 P1-7): 입력이 멈추면(0.2초) 엔진에 묻는다. 제목·폴더 이름은 화면에서 바로 거른다
  // 답이 어느 검색어 것인지 함께 둔다: 검색어를 바꾼 직후 앞 검색어 결과로 거르지 않게
  let found = $state<{ q: string; by: Record<string, Hit> }>({ q: "", by: {} });
  const hits = $derived(found.q === query.trim() ? found.by : {});
  $effect(() => {
    const q = query.trim();
    if (!q) return;
    let gone = false;
    const timer = setTimeout(() => {
      api
        .search(q)
        .then((list) => !gone && (found = { q, by: Object.fromEntries(list.map((h) => [h.id, h])) }))
        .catch(() => {});
    }, 200);
    return () => {
      gone = true;
      clearTimeout(timer);
    };
  });
  /** 미리보기에서 검색어 자리를 나눈다(굵게 보이려고). 대소문자는 가리지 않는다 */
  function parts(text: string, q: string): { t: string; on: boolean }[] {
    const low = text.toLowerCase();
    const k = q.trim().toLowerCase();
    if (!k) return [{ t: text, on: false }];
    const out: { t: string; on: boolean }[] = [];
    let i = 0;
    for (let at = low.indexOf(k); at >= 0; at = low.indexOf(k, i)) {
      if (at > i) out.push({ t: text.slice(i, at), on: false });
      out.push({ t: text.slice(at, at + k.length), on: true });
      i = at + k.length;
    }
    if (i < text.length) out.push({ t: text.slice(i), on: false });
    return out;
  }
  function openHit(r: Row) {
    const h = hits[r.id];
    if (h) ui.focus = { id: r.id, index: h.index };
    ui.open(r.id);
  }
  let folded = $state<Record<string, boolean>>({});
  let menu = $state<string | null>(null);
  let newBtn = $state<HTMLButtonElement>();
  /** ⋯ 메뉴 안에서 지금 보는 단계(이슈 403). 메뉴를 열 때마다 맨 위로 */
  let menuView = $state<"main" | "share" | "export">("main");
  function openSub(v: "main" | "share" | "export") {
    menuView = v;
    // 들어간 단계의 첫 항목에 초점을 둬서 키보드로도 이어 고른다
    queueMicrotask(() => document.querySelector<HTMLElement>(".row.menuon .menu button")?.focus());
  }
  type Way = { key: string; name: string; sub: string; go: () => void };
  /** 공유 갈래: 누구에게·어떻게(이슈 403). 이름 순서는 가벼운 것에서 무거운 것으로 */
  function shareWays(id: string): Way[] {
    const close = () => (menu = null);
    return [
      { key: "link", name: t("링크 복사"), sub: t("메모·문서에 붙여 두면 이 컴퓨터에서 눌러 바로 열어요"),
        go: () => { close(); void copyText(`calcifer://chat/${id}`, t("대화 링크를 복사했어요. 메모에 붙여 두면 눌러서 바로 열 수 있어요.")); } },
      { key: "zip", name: t("결과 공유"), sub: t("만든 파일을 골라 zip 하나로 묶어 보내요"), go: () => { close(); ui.share(id); } },
      { key: "lan", name: t("같은 와이파이로 보여 주기"), sub: t("같은 와이파이의 휴대폰·컴퓨터에서 이 폴더를 링크로 열어요"), go: () => { close(); ui.lanning = id; } },
      { key: "team", name: t("함께 쓰기"), sub: t("함께 쓰는 폴더(iCloud·Dropbox 등)에서 동료와 대화·결과를 같이 봐요"), go: () => { close(); ui.teaming = id; } },
      { key: "pack", name: t("팀 꾸러미"), sub: t("이 폴더의 지침·스킬·연결을 동료에게 줄 꾸러미로 만들어요"), go: () => { close(); ui.packing = { id }; } },
      { key: "cloud", name: t("클라우드로 넘기기"), sub: t("이 폴더의 일을 Claude Code 클라우드로 넘겨 맥을 덮어도 계속해요"), go: () => { close(); ui.clouding = id; } },
    ];
  }
  function exportWays(id: string): Way[] {
    return [
      { key: "pdf", name: t("PDF"), sub: t("인쇄하거나 그대로 보내기 좋은 문서"), go: () => exportChat(id, "pdf") },
      { key: "html", name: t("웹페이지"), sub: t("브라우저로 여는 파일 하나"), go: () => exportChat(id, "html") },
      { key: "md", name: t("마크다운"), sub: t("메모 앱·노션에 붙여 넣기 좋은 글"), go: () => exportChat(id, "md") },
    ];
  }
  let editing = $state<string | null>(null);
  let editText = $state("");
  // 줄 끝 지난 시간(#118). 도는 대화가 있으면 1초, 없으면 30초마다 다시 센다
  let now = $state(Math.floor(Date.now() / 1000));

  // 목록 폭(이슈 372): 넓은 창에서는 오른쪽 끝을 끌어 조절하고 설정에 남긴다. 좁은 창(1100px 미만)은 236px 그대로
  const SIDE = { narrow: 236, base: 300, min: 220, max: 420, step: 16 };
  let winW = $state(1280);
  let dragW = $state<number | null>(null);
  const clampW = (w: number) => Math.round(Math.min(SIDE.max, Math.max(SIDE.min, w)));
  const wide = $derived(winW >= 1100);
  const sideW = $derived(wide ? clampW(dragW ?? ui.prefs.sidebar_width ?? SIDE.base) : SIDE.narrow);
  let dragFrom: { x: number; w: number } | null = null;
  function gripDown(e: PointerEvent) {
    (e.currentTarget as HTMLElement).setPointerCapture?.(e.pointerId);
    dragFrom = { x: e.clientX, w: sideW };
  }
  function gripMove(e: PointerEvent) {
    if (dragFrom) dragW = clampW(dragFrom.w + e.clientX - dragFrom.x);
  }
  function gripUp() {
    if (dragFrom && dragW !== null) void ui.setPref("sidebar_width", dragW);
    dragFrom = null;
    dragW = null;
  }
  function gripKey(e: KeyboardEvent) {
    const d = e.key === "ArrowLeft" ? -SIDE.step : e.key === "ArrowRight" ? SIDE.step : 0;
    if (e.key === "Home") void ui.setPref("sidebar_width", SIDE.base);
    else if (d) void ui.setPref("sidebar_width", clampW(sideW + d));
    else return;
    e.preventDefault();
  }
  const ticking = $derived(ui.rows.some((r) => r.live));
  $effect(() => {
    const timer = setInterval(() => (now = Math.floor(Date.now() / 1000)), ticking ? 1000 : 30000);
    return () => clearInterval(timer);
  });

  // 묶음 머리에는 안에서 가장 급한 상태(확인 > 진행 > 실패 > 새 답)를 보인다
  const ORDER: (Status | "pick")[] = ["waiting", "pick", "running", "queued", "failed", "unread"];
  function worst(rows: Row[]): Status | "pick" | "none" {
    return ORDER.find((s) => rows.some((r) => shownStatus(r) === s)) ?? "none";
  }

  // 상위 폴더 → 하위 폴더 → 대화 → 딸린 대화(이슈 327·363). 묶는 계산은 foldertree.ts, 규칙은 .claude/skills/calcifer-folder-list
  const groups = $derived.by(() => {
    const q = query.trim().toLowerCase();
    if (!q) return folderTree(ui.rows);
    // 묶음 머리 이름(부모 이름으로 만든 '웹' 등)으로 찾아도 그 묶음 줄이 다 보이게: 모양은 전체 목록으로 먼저 만든다
    const named = new Set(folderTree(ui.rows).filter((g) => g.name.toLowerCase().includes(q)).flatMap((g) => g.rows.map((r) => r.id)));
    const shown = ui.rows.filter((r) => named.has(r.id) || r.title.toLowerCase().includes(q) || (r.origin_name ?? r.folder_name).toLowerCase().includes(q) || !!hits[r.id]);
    return folderTree(ui.rows, shown);
  });
  // 검색 중 접기는 따로 둔다: 검색 중에는 다 펼쳐 보이되 누르면 바로 접히고, 검색을 지우면 버린다
  let searchFolded = $state<Record<string, boolean>>({});
  $effect(() => {
    if (!query.trim()) searchFolded = {};
  });
  const opened = (key: string) => (query.trim() ? !searchFolded[key] : !folded[key]);
  function toggle(key: string) {
    if (query.trim()) searchFolded[key] = !searchFolded[key];
    else {
      folded[key] = !folded[key];
      saveFolds();
    }
  }
  // 접은 묶음·하위 폴더는 설정에 남겨 다시 켜도 그대로 둔다(이슈 383). 검색 중 접기는 남기지 않는다.
  // 지금 목록에 없는 묶음·폴더의 키는 저장할 때 걸러 내 쌓이지 않게 한다(엔진도 개수·길이를 막는다)
  const FOLDS_MAX = 300;
  const KEY_BYTES = 4096; // 엔진 pref_ok 와 같은 한도. 한글 경로는 글자당 3바이트라 글자 수가 아니라 바이트로 잰다
  const fits = (k: string) => new TextEncoder().encode(k).length <= KEY_BYTES;
  function saveFolds() {
    const keys = new Set(folderTree(ui.rows).flatMap((g) => [g.key, subsKey(g.key), ...g.subs.map((f) => folderKey(f.folder))]));
    const list = Object.keys(folded).filter((k) => folded[k] && keys.has(k) && fits(k)).slice(0, FOLDS_MAX);
    void ui.setPref("folded", list);
  }
  let foldsRead = false;
  // 설정은 목록보다 먼저 읽힌다: 읽히는 즉시 적용해 목록이 펼쳐졌다 접히며 깜빡이지 않게 한다
  $effect(() => {
    if (foldsRead || (!ui.prefs.folded && !ui.loaded)) return;
    foldsRead = true;
    untrack(() => {
      for (const k of ui.prefs.folded ?? []) folded[k] = true;
      revealActive(); // 켤 때 연 대화가 접힌 묶음 안에 숨지 않게
    });
  });
  /** 하위 폴더 접기 키(묶음 머리 접기와 따로) */
  const subsKey = (key: string) => `${key}#subs`;
  /** 하위 폴더 하나 접기 키(이슈 379). 묶음 키와 겹치지 않게 앞에 붙인다 */
  const folderKey = (folder: string) => `sub#${folder}`;
  // 지금 연 대화가 접힌 묶음·하위 폴더 안에 있으면 펼친다(새 하위 폴더에서 연 대화가 숨지 않게)
  // 연 대화가 바뀔 때만 본다: 접기·목록 변화까지 지켜보면 그 대화가 든 묶음을 접을 수 없다
  function revealActive() {
    const id = ui.active;
    const g = groups.find((x) => x.rows.some((r) => r.id === id));
    if (!g) return;
    if (folded[g.key]) folded[g.key] = false;
    const sub = g.subs.find((f) => f.rows.some((r) => r.id === id));
    if (sub && folded[subsKey(g.key)]) folded[subsKey(g.key)] = false;
    if (sub && folded[folderKey(sub.folder)]) folded[folderKey(sub.folder)] = false;
  }
  $effect(() => {
    void ui.active;
    untrack(revealActive);
  });
  /** 하위 폴더 칩: 가장 급한 상태와 그 상태인 하위 폴더 수(작업 중·확인 대기·고를 것이 있을 때만). 접어도 보인다 */
  const BUSY: string[] = ["waiting", "pick", "running", "queued"];
  function urgent(subs: Folder[]): { status: Status | "pick"; n: number } | null {
    const w = worst(subs.flatMap((f) => f.rows));
    // 확인 기다림과 고를 것은 같은 물음표라(이슈 371) 수도 함께 센다
    const look = (s: string) => (s === "pick" ? "waiting" : s);
    return w !== "none" && BUSY.includes(w) ? { status: w, n: subs.filter((f) => look(worst(f.rows)) === look(w)).length } : null;
  }
  const convCount = (fs: Folder[]) => fs.reduce((n, f) => n + f.nodes.length, 0);
  /** 딸린 줄에 보일 이름: 엔진이 붙인 제목("부모 제목 (안 1)") 그대로면 짧은 이름표만, 사용자가 이름을 바꿨으면 그 제목 */
  const kidName = (r: Row) => (r.label && r.title.endsWith(` (${r.label})`) ? r.label : r.title);

  async function exportChat(id: string, format: "md" | "html" | "pdf") {
    menu = null;
    try {
      if (format === "pdf") ui.say(t("PDF 를 만드는 중이에요…"));
      const p = await api.exportChat(id, format);
      if (p) ui.say(t("내보냈어요: {path}", { path: p }));
    } catch (e) {
      ui.say(errText(e), true);
    }
  }

  function reveal(id: string) {
    menu = null;
    api.reveal(id).catch((e) => ui.say(errText(e), true));
  }

  function startRename(r: Row) {
    menu = null;
    editing = r.id;
    editText = r.title;
  }

  async function finishRename(r: Row) {
    if (editing !== r.id) return;
    editing = null;
    if (editText.trim() && editText.trim() !== r.title) {
      const { api, errText } = await import("../app");
      try {
        await api.rename(r.id, editText.trim());
        await ui.refresh();
      } catch (e) {
        ui.say(errText(e), true);
      }
    }
  }

  function keyRename(e: KeyboardEvent, r: Row) {
    if (e.key === "Enter" && !e.isComposing) finishRename(r);
    if (e.key === "Escape") editing = null;
  }

  function focus(node: HTMLInputElement) {
    node.focus();
    node.select();
  }
</script>

<svelte:window bind:innerWidth={winW} onclick={() => (menu = null)} />

{#snippet folderRows(f: Folder)}
  {#each f.nodes as n (n.row.id)}
    {@render rowItem(n.row, null)}
    {#if n.kids.length}
      <div class="kids" role="group" aria-label={t("'{name}'에 딸린 대화", { name: n.row.title })}>
        {#each n.kids as k (k.id)}{@render rowItem(k, n.row)}{/each}
      </div>
    {/if}
  {/each}
{/snippet}


{#snippet rowItem(r: Row, parent: Row | null)}
{@const kid = !!parent}
          <div class="row" class:kid class:sel={ui.active === r.id} class:bold={r.status === "unread"} class:menuon={menu === r.id}>
            {#if editing === r.id}
              <input class="edit" bind:value={editText} use:focus onblur={() => finishRename(r)} onkeydown={(e) => keyRename(e, r)} aria-label={t("대화 이름")} />
            {:else}
              {@const line = rowLine(r, now, ui.resume[r.id])}
              {@const hit = query.trim() ? hits[r.id] : undefined}
              {@const tip = parent ? t("'{parent}' 대화에서 따로 맡긴 대화예요: {title}", { parent: parent.title, title: r.title }) : r.title}
              <!-- 한 줄(이슈 372): 상태 아이콘 · 서비스 아이콘 · 제목 · 모델 · 시간. 폭이 모자라면 제목이 먼저 준다.
                   상태 글은 툴팁(둘째 줄)과 화면 읽기 프로그램(.sub, 눈에는 숨김)에 준다 -->
              <button class="open" class:hitrow={!!hit} type="button" onclick={() => openHit(r)} ondblclick={() => startRename(r)} title={line && !hit ? [tip, line.state, line.model].filter(Boolean).join("\n") : tip}
                aria-label={r.title} aria-describedby={hit ? `hit-${r.id}` : line ? `sub-${r.id}` : undefined}>
                <StatusIcon status={shownStatus(r)} />
                {#if hit}
                  <span class="lines">
                    <span class="t">{kid ? kidName(r) : r.title}</span>
                    <span class="hit" id="hit-{r.id}">{#each parts(hit.snippet, query) as p}{#if p.on}<b>{p.t}</b>{:else}{p.t}{/if}{/each}{#if hit.count > 1}<span class="more-hits"> {t("(외 {n}곳)", { n: hit.count - 1 })}</span>{/if}</span>
                  </span>
                {:else}
                  {#if line}<span class="svc" aria-hidden="true"><ServiceIcon kind={serviceOf(r.meta, "Claude Code")} size={12} /></span>{/if}
                  <span class="t">{kid ? kidName(r) : r.title}</span>
                  {#if r.desktop}<span class="desk" title={t("Claude 데스크톱 앱에서 쓰던 대화를 복사해 왔어요. 여기서 보내면 이 복사본으로 이어 가요.")}>{t("데스크톱 앱")}</span>{/if}
                  {#if line}
                    {#if line.model}<span class="model">{line.model}</span>{/if}
                    {#if r.status === "unread"}<span class="dot" aria-hidden="true"></span>{/if}
                    {#if line.time}<span class="time" class:live={!!r.live && r.status === "running"}>{line.time}</span>{/if}
                    <span class="sub" id="sub-{r.id}">{line.state}</span>
                  {/if}
                {/if}
              </button>
              <button class="more" type="button" aria-label={t("{name} 메뉴", { name: r.title })} onclick={(e) => { e.stopPropagation(); menuView = "main"; menu = menu === r.id ? null : r.id; }}>⋯</button>
              {#if menu === r.id}
                <!-- 묶음(이슈 403): 대화 / 보내기 / 폴더 / 지우기. 공유·내보내기는 같은 자리에서 한 단계 들어가 설명과 함께 고른다 -->
                <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions, a11y_interactive_supports_focus -->
                <div class="menu" class:wide={menuView !== "main"} role="menu" onclickcapture={toMenuButton} aria-label={menuView === "share" ? t("공유") : menuView === "export" ? t("내보내기") : t("{name} 메뉴", { name: r.title })}
                  onclick={(e) => e.stopPropagation()}>
                  {#if menuView === "main"}
                    <button type="button" role="menuitem" onclick={() => startRename(r)}>{t("이름 바꾸기")}</button>
                    <button type="button" role="menuitem" onclick={() => { menu = null; ui.scheduling = { id: r.id }; }}>{t("정해진 시간마다 돌리기")}</button>
                    <hr />
                    <button type="button" role="menuitem" aria-haspopup="menu" onclick={() => openSub("share")}>{t("공유…")}</button>
                    <button type="button" role="menuitem" aria-haspopup="menu" onclick={() => openSub("export")}>{t("내보내기…")}</button>
                    <hr />
                    <button type="button" role="menuitem" onclick={() => { menu = null; ui.guiding = r.id; }}>{t("폴더 지침")}</button>
                    <button type="button" role="menuitem" onclick={() => reveal(r.id)}>{t("폴더 열기")}</button>
                    <hr />
                    <button type="button" role="menuitem" class="danger" onclick={async () => { menu = null; if (await ui.ask(t("'{name}' 대화를 지울까요? 이 대화의 기록과 변경 되돌리기 사본도 함께 지워지고, 되돌릴 수 없어요.", { name: r.title }), t("지우기"), t("취소"), "danger")) ui.remove(r.id); }}>{t("대화 지우기")}</button>
                  {:else}
                    <button type="button" class="up" onclick={() => openSub("main")}>‹ {menuView === "share" ? t("공유") : t("내보내기")}</button>
                    {#each menuView === "share" ? shareWays(r.id) : exportWays(r.id) as w (w.name)}
                      <button type="button" role="menuitem" class="way" aria-label={w.name} aria-describedby="way-{r.id}-{w.key}" onclick={w.go}>
                        <b>{w.name}</b><span id="way-{r.id}-{w.key}">{w.sub}</span>
                      </button>
                    {/each}
                  {/if}
                </div>
              {/if}
            {/if}
          </div>
{/snippet}

<aside class="side" style:width="{sideW}px">
{#if wide}
  <!-- 끌어서 목록 폭 조절(두 번 누르거나 Home 키면 처음 폭). 키보드로 움직이는 창 나누기(separator)는 WAI-ARIA 에서 초점을 받는 요소라 경고를 끈다 -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <div class="grip" role="separator" tabindex="0" aria-orientation="vertical" aria-label={t("목록 폭")} title={t("끌어서 목록 폭을 바꿔요. 두 번 누르면 처음 폭으로 돌아가요")}
    aria-valuenow={sideW} aria-valuetext={t("{n}픽셀", { n: sideW })} aria-valuemin={SIDE.min} aria-valuemax={SIDE.max} class:on={dragW !== null}
    onpointerdown={gripDown} onpointermove={gripMove} onpointerup={gripUp} onpointercancel={gripUp} onkeydown={gripKey}
    ondblclick={() => void ui.setPref("sidebar_width", SIDE.base)}></div>
{/if}
{#if ui.active === SETTINGS}
  <button class="back" type="button" onclick={() => ui.leaveSettings()}>
    <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M10 3.5 5.5 8l4.5 4.5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></svg>
    {t("대화로 돌아가기")}
  </button>
  <div class="stitle">{t("설정")}</div>
  <nav class="snav" aria-label={t("설정 메뉴")}>
    {#each SETTINGS_PAGES as [key, label]}
      <button type="button" class:on={ui.settingsPage === key} aria-current={ui.settingsPage === key ? "page" : undefined}
        onclick={() => (ui.settingsPage = key)}><Icon name={key} />{t(label)}</button>
    {/each}
  </nav>
  <div class="side-bottom">
    <div class="ver"><span data-testid="version">{ui.version ? `Calcifer ${ui.version}` : "Calcifer"}</span></div>
  </div>
{:else}
  <div class="brand"><img class="logo" src={logo} alt="" />Calcifer</div>
  <!-- ＋ 메뉴(이슈 432): 무엇을 새로 만들지 고르는 메뉴를 연다. 메뉴는 App 의 NewMenu 하나 -->
  <button class="btn new" type="button" data-newmenu aria-haspopup="menu" aria-expanded={!!ui.newMenu && ui.newMenu.from === newBtn}
    bind:this={newBtn} onclick={(e) => ui.toggleNewMenu(e.currentTarget, "left")}>＋ {t("새 대화")}</button>
  <input class="search" type="search" placeholder={t("대화 검색")} bind:value={query} aria-label={t("대화 검색")} />
  <div class="section">{t("프로젝트")}</div>
  <nav class="chats" aria-label={t("대화 목록")}>
    {#if !groups.length}
      <p class="empty">{query ? t("찾는 대화가 없어요.") : t("아직 대화가 없어요.")}</p>
    {/if}
    {#each groups as g (g.key)}
      {@const all = g.head ? [g.head, ...g.subs] : g.subs}
      {@const convs = convCount(all)}
      <div class="group" class:gathered={!g.head && g.nested}
        title={!g.head && g.nested ? t("{path}\n안에 있는 폴더를 모아 보여요", { path: tildePath(g.key) }) : tildePath(g.key)}>
        <button class="fold" type="button" onclick={() => toggle(g.key)} aria-expanded={opened(g.key)}>
          <span class="caret" aria-hidden="true"><Caret open={opened(g.key)} /></span>
          <!-- 안에 작업 폴더를 묶은 묶음은 겹친 폴더, 혼자인 폴더는 한 장(이슈 384). 테두리 상자로 구분하던 것은 뜻이 바로 읽히지 않았다 -->
          {#if g.head?.repo}
            <span class="lead" role="img" title={t("저장 기록이 있는 폴더예요. 바꾼 내용을 기록으로 남길 수 있어요")} aria-label={t("저장 기록이 있는 폴더예요. 바꾼 내용을 기록으로 남길 수 있어요")}><Icon name={g.nested ? "repos" : "repo"} size={g.nested ? 16 : 14} /></span>
          {:else if g.nested}
            <span class="lead" title={t("안에 작업 폴더를 묶었어요")} aria-hidden="true"><Icon name="folders" size={16} /></span>
          {:else}
            <span class="lead" aria-hidden="true"><Icon name="folder" size={14} /></span>
          {/if}
          <span class="gname">{g.name}</span>
          <StatusIcon status={worst(g.rows)} />
          <span class="count" title={g.rows.length > convs ? t("대화 {n}개, 딸린 대화 {k}개", { n: convs, k: g.rows.length - convs }) : t("대화 {n}개", { n: convs })}>{convs}</span>
        </button>
        <button class="plus" type="button" title={t("이 폴더에서 새 대화")} aria-label={t("{name} 폴더에서 새 대화", { name: g.name })} onclick={() => ui.startIn(g.head?.folder ?? g.key)}>＋</button>
      </div>
      {#if opened(g.key)}
        <div class="tree">
          {#if g.head}{@render folderRows(g.head)}{/if}
          {#if g.subs.length}
            {@const u = urgent(g.subs)}
            <button class="subs-toggle" type="button" onclick={() => toggle(subsKey(g.key))} aria-expanded={opened(subsKey(g.key))}
              title={u ? t("가장 급한 상태인 폴더 {n}개", { n: u.n }) : t("안에 있는 폴더 {n}개", { n: g.subs.length })}>
              <Icon name="folder" size={12} />
              <span>{t("폴더 {n}개", { n: g.subs.length })}</span>
              {#if u}<span class="busy"><StatusIcon status={u.status} />{u.n}</span>{/if}
              <span class="toggle-caret" aria-hidden="true"><Caret open={opened(subsKey(g.key))} /></span>
            </button>
            {#if opened(subsKey(g.key))}
              <div role="group" aria-label={t("'{name}' 안의 폴더", { name: g.name })}>
                {#each g.subs as f (f.folder)}
                  <div class="subhead" title={tildePath(f.folder)}>
                    <!-- 하위 폴더도 하나씩 접는다(이슈 379). 접어도 그 폴더의 가장 급한 상태는 이름 뒤에 남는다 -->
                    <button class="subfold" type="button" onclick={() => toggle(folderKey(f.folder))} aria-expanded={opened(folderKey(f.folder))}>
                      <span class="caret" aria-hidden="true"><Caret open={opened(folderKey(f.folder))} /></span>
                      {#if f.repo}
                        <span class="kind" role="img" title={t("저장 기록이 있는 폴더예요. 바꾼 내용을 기록으로 남길 수 있어요")} aria-label={t("저장 기록이 있는 폴더예요. 바꾼 내용을 기록으로 남길 수 있어요")}><Icon name="repo" size={14} /></span>
                      {:else}
                        <span class="kind" aria-hidden="true"><Icon name="folder" size={14} /></span>
                      {/if}
                      <span class="sname">{f.name}</span>
                      <StatusIcon status={worst(f.rows)} />
                      <!-- 대화가 하나뿐이면 그 대화 줄에 같은 시간이 있어 빼고, 둘 이상일 때만 가장 최근 시간을 보인다 -->
                      {#if f.updated && f.nodes.length > 1}<span class="when">{ago(f.updated, now)}</span>{/if}
                    </button>
                    <button class="plus" type="button" title={t("이 폴더에서 새 대화")} aria-label={t("{name} 폴더에서 새 대화", { name: f.name })} onclick={() => ui.startIn(f.folder)}>＋</button>
                  </div>
                  {#if opened(folderKey(f.folder))}<div class="tree inner">{@render folderRows(f)}</div>{/if}
                {/each}
              </div>
            {/if}
          {/if}
        </div>
      {/if}
    {/each}
  </nav>
  <div class="side-bottom">
    <!-- 버전은 설정 화면 왼쪽 아래에만, 사용량은 받은 값이 있을 때만(이슈 431 진단 P3: '사용 ◈ – ❄ –'를 읽을 수 없음) -->
    <UsageBar quiet />
    <div class="ver">
      <button class="btn ghost gear" type="button" onclick={() => ui.openSettings()}>
        <Icon name="gear" size={14} />
        {t("설정")}
      </button>
    </div>
    {#if ui.update}
      <button class="update" type="button" disabled={ui.installing !== null} onclick={() => ui.openUpdate()}>{ui.installing === null
        ? ui.updateReady === ui.update.version ? t("새 버전 {v} 으로 다시 켜기", { v: ui.update.version })
        : ui.canInstall ? t("새 버전 {v} 업데이트", { v: ui.update.version }) : t("새 버전 {v} 받기", { v: ui.update.version })
        : ui.installing < 0 ? t("새 버전 받는 중") : t("새 버전 받는 중 {p}%", { p: ui.installing })}</button>
    {/if}
  </div>
{/if}
</aside>

<style>
  .side {
    position: relative; width: 236px; flex: none; container: side / inline-size; display: flex; flex-direction: column; min-height: 0;
    padding: 16px 12px 12px; background: var(--sidebar); border-right: 1px solid var(--border);
    font-size: var(--fs-small); /* 목록 글자는 이름 단계(13), 본문(14)보다 한 단계 아래(이슈 431) */
  }
  .grip { position: absolute; top: 0; bottom: 0; right: -3px; width: 6px; z-index: 5; cursor: col-resize; touch-action: none; }
  .grip:hover, .grip.on, .grip:focus-visible { background: var(--border-strong); }
  .brand { display: flex; align-items: center; gap: 8px; padding: 0 6px 12px; font-weight: 700; font-size: var(--fs-window); }
  .logo { width: 24px; height: 24px; }
  .btn { padding: 9px 12px; text-align: center; }
  .btn.ghost { text-align: left; }
  .search {
    margin: 8px 0 14px; border: 1px solid transparent; border-radius: var(--r-md); padding: 8px 10px;
    background: var(--surface-hover); color: var(--text-1); font: inherit;
  }
  /* 테두리가 없어 안내 글이 칸을 알아보는 단서다 */
  .search::placeholder { color: var(--text-3); opacity: 1; }
  .section { font-size: var(--fs-tiny); font-weight: 600; color: var(--text-3); padding: 0 6px 6px; letter-spacing: .02em; }
  .chats { flex: 1; overflow-y: auto; min-height: 0; margin: 0 -4px; padding: 0 4px 12px; }
  .empty { color: var(--text-3); font-size: var(--fs-small); padding: 4px 6px; margin: 0; text-wrap: pretty; word-break: keep-all; }
  .group { display: flex; align-items: center; }
  .fold {
    flex: 1; min-width: 0; display: flex; align-items: center; gap: 6px; padding: 6px; border: 0; background: none;
    font-weight: 600; cursor: pointer; border-radius: var(--r-md); text-align: left;
  }
  .fold:hover { background: var(--surface-hover); }
  .caret { color: var(--text-3); width: 10px; display: inline-grid; place-items: center; flex: none; }
  .gname { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .count { color: var(--text-3); font-weight: 400; font-size: var(--fs-small); }
  .plus { width: 24px; height: 24px; border: 0; background: none; color: var(--text-3); cursor: pointer; border-radius: var(--r-sm); }
  .plus:hover { background: var(--surface-hover); color: var(--text-1); }
  /* 폴더 묶음(이슈 363). 규칙은 .claude/skills/calcifer-folder-list.
     머리 앞 칸은 18px 로 고정해 묶음(상자)과 혼자인 폴더(아이콘)의 이름 시작이 같다 */
  .lead { flex: none; width: 18px; height: 18px; display: inline-grid; place-items: center; color: var(--text-2); }
  .group.gathered .gname { color: var(--text-2); } /* 대화한 적 없는 부모 이름으로 모은 묶음 */
  .subs-toggle {
    display: inline-flex; align-items: center; gap: 5px; margin: 4px 0 4px 6px; padding: 3px 7px;
    border: 1px solid var(--border); border-radius: var(--r-sm); background: var(--surface); color: var(--text-2);
    font: inherit; font-size: var(--fs-tiny); cursor: pointer; white-space: nowrap;
  }
  .subs-toggle:hover { background: var(--surface-hover); color: var(--text-1); }
  .subs-toggle .busy { display: inline-flex; align-items: center; gap: 3px; margin-left: 2px; padding-left: 6px; border-left: 1px solid var(--border); font-variant-numeric: tabular-nums; }
  .toggle-caret { color: var(--text-3); display: inline-grid; place-items: center; }
  .subhead { position: relative; display: flex; align-items: center; padding: 2px 0 0 2px; color: var(--text-2); font-weight: 500; }
  .subfold {
    flex: 1; min-width: 0; display: flex; align-items: center; gap: 6px; padding: 3px 4px; border: 0; background: none;
    color: inherit; font: inherit; cursor: pointer; border-radius: var(--r-md); text-align: left;
  }
  .subfold:hover { background: var(--surface-hover); }
  .subhead::before { content: ""; position: absolute; left: -7px; top: 50%; width: 6px; border-top: 1px solid var(--border-strong); }
  .sname { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .when { flex: none; color: var(--text-3); font-weight: 400; font-size: var(--fs-tiny); font-variant-numeric: tabular-nums; }
  /* 하위 폴더 대화는 12px 만 더 들여쓴다: 바깥 .tree 의 padding 7 + 선 1 을 물려받으므로 margin 은 4 */
  .tree.inner { margin: 0 0 4px 4px; }
  .row { position: relative; display: flex; align-items: center; border-radius: var(--r-md); color: var(--text-2); }
  .row:hover { background: var(--surface-hover); }
  /* 고른 대화: 목록 바탕 위로 띄운 면(이슈 431) */
  /* 고른 줄은 회색 면(탭·설정 목록과 같은 방식). 흰 면+고리는 단추와 헷갈리고 다크에서 hover 보다 옅어 보였다(이슈 431 디자인 리뷰) */
  .row.sel { background: var(--surface-selected); color: var(--text-1); }
  .row.sel .t { font-weight: 500; }
  .row.bold .t { color: var(--text-1); font-weight: 700; }
  /* 나무 구조(이슈 327): 폴더 아래 대화, 대화 아래 딸린 대화를 세로 선과 들여쓰기로 잇는다 */
  .tree { margin: 0 0 6px 11px; padding-left: 7px; border-left: 1px solid var(--border-strong); }
  .kids { margin-left: 16px; padding-left: 6px; border-left: 1px solid var(--border-strong); }
  .row.kid .open { padding-top: 4px; padding-bottom: 4px; }
  .tree .open { padding-left: 6px; } /* 들여쓴 만큼 글자 칸을 되찾는다 */
  /* 새 답 초록 점은 줄 끝 시간 앞에 붙는다(한 줄, 이슈 372). 마우스를 올리면 ⋯ 버튼과 함께 숨는다 */
  .dot { flex: none; width: 7px; height: 7px; border-radius: 50%; background: var(--success); }
  .kind { display: inline-grid; place-items: center; flex: none; color: var(--text-2); }
  .open {
    flex: 1; min-width: 0; display: flex; align-items: center; gap: 6px; padding: 7px 6px 7px 10px;
    border: 0; background: none; color: inherit; cursor: pointer; text-align: left;
  }
  /* 검색 결과 줄은 찾은 문장이 아래에 붙어 두 줄: 앞 아이콘은 제목 줄과 가운데를 맞춘다(1lh 를 모르는 웹뷰는 앞 값) */
  .open.hitrow { align-items: flex-start; }
  .open.hitrow > :global(.ico) { height: 17px; height: 1lh; }
  .lines { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .lines .t { margin-right: 22px; }
  .svc { flex: none; display: inline-grid; place-items: center; width: 12px; }
  /* 폭이 모자라면 제목만 준다. 모델 이름은 반쯤 잘리면 읽히지 않아 줄이지 않고, 목록이 좁으면 통째로 숨긴다 */
  .t { flex: 1 1 auto; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .hit { font-size: var(--fs-tiny); color: var(--text-2); display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; word-break: keep-all; overflow-wrap: anywhere; }
  .hit b { color: var(--text-1); font-weight: 600; }
  .more-hits { color: var(--text-3); margin-left: 4px; }
  /* 상태 글은 눈에는 숨기고 화면 읽기 프로그램이 제목 다음에 읽는다(aria-describedby) */
  .sub { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
  /* 목록이 좁으면(작은 창 236px) 제목과 모델이 함께 잘려 읽히지 않는다: 모델은 숨기고 툴팁으로만 */
  @container side (max-width: 259px) { .model { display: none; } }
  .desk { flex: none; white-space: nowrap; font-size: var(--fs-tiny); color: var(--text-2); border: 1px solid var(--border); border-radius: var(--r-sm); padding: 0 4px; }
  .model { flex: none; white-space: nowrap; font-size: var(--fs-tiny); color: var(--text-3); }
  .time { flex: none; font-size: var(--fs-tiny); color: var(--text-3); font-variant-numeric: tabular-nums; }
  .time.live { color: var(--primary); }
  /* ⋯ 버튼은 줄 끝 시간 자리에 겹친다. 마우스를 올리거나 버튼에 키보드 초점이 오면 시간·점을 숨기고 버튼을 보인다.
     고른 줄도 시간(작업 중이면 '2/4')은 그대로 보인다 */
  /* 고른 줄 바탕에서는 흐린 글자(text-3)가 대비 4.5:1 에 못 미쳐 한 단계 진하게(이슈 431) */
  .row.sel :is(.time, .model, .more-hits, .more) { color: var(--text-2); }
  .more { position: absolute; right: 2px; top: 50%; transform: translateY(-50%); width: 24px; height: 22px; border: 0; background: none; color: var(--text-3); cursor: pointer; opacity: 0; border-radius: var(--r-sm); }
  .row:hover .more, .more:focus-visible, .row.menuon .more { opacity: 1; }
  :is(.row:hover, .row.menuon, .row:has(.more:focus-visible)) .open:not(.hitrow) :is(.time, .dot) { visibility: hidden; }
  .open.hitrow ~ .more { top: 4px; transform: none; }
  .menu {
    position: absolute; right: 0; top: 100%; z-index: 10; display: flex; flex-direction: column; min-width: 140px;
    background: var(--surface); border: 1px solid var(--border); border-radius: var(--r-md); padding: 4px;
    border-color: var(--border-strong); box-shadow: var(--shadow-pop);
  }
  .menu button { border: 0; background: none; text-align: left; padding: 7px 10px; border-radius: var(--r-sm); cursor: pointer; }
  .menu button:hover { background: var(--surface-hover); }
  .menu .danger { color: var(--danger); }
  .menu hr { border: 0; border-top: 1px solid var(--border); margin: 4px 6px; }
  .menu.wide { width: 264px; max-width: calc(100% - 4px); }
  .menu .up { color: var(--text-2); font-size: var(--fs-small); }
  .menu .way { display: flex; flex-direction: column; gap: 2px; word-break: keep-all; }
  .menu .way span { color: var(--text-2); font-size: var(--fs-small); }
  .edit { flex: 1; margin: 3px 4px; padding: 4px 6px; font: inherit; border: 1px solid var(--focus); border-radius: var(--r-sm); background: var(--surface); color: var(--text-1); }
  .back {
    display: flex; align-items: center; gap: 6px; padding: 7px 8px; margin-bottom: 10px; border: 0; background: none;
    color: var(--text-2); font-size: var(--fs-small); cursor: pointer; border-radius: var(--r-md); text-align: left;
  }
  .back:hover { background: var(--surface-hover); color: var(--text-1); }
  .back svg { width: 14px; height: 14px; flex: none; }
  .stitle { font-weight: 700; font-size: var(--fs-window); padding: 0 8px 10px; }
  .snav { flex: 1; display: flex; flex-direction: column; gap: 2px; overflow-y: auto; min-height: 0; }
  .snav button {
    display: flex; align-items: center; gap: 10px; text-align: left; border: 0; background: none; padding: 8px 10px; border-radius: var(--r-md);
    color: var(--text-2); cursor: pointer; font-size: var(--fs-body);
  }
  .snav button:hover { background: var(--surface-hover); }
  .snav button.on { background: var(--surface-selected); color: var(--text-1); font-weight: 600; }
  .snav button :global(.i) { color: var(--text-3); }
  .snav button.on :global(.i) { color: var(--text-1); }
  .side-bottom { display: flex; flex-direction: column; gap: 2px; border-top: 1px solid var(--border); padding-top: 8px; }
  .ver { display: flex; align-items: center; justify-content: space-between; padding: 6px 6px 0; color: var(--text-3); font-size: var(--fs-small); }
  .gear { display: flex; align-items: center; gap: 6px; padding: 6px 8px; }
  .update {
    margin-top: 6px; padding: 7px 10px; border: 1px solid transparent; border-radius: var(--r-md);
    background: var(--accent-soft); color: var(--accent-text); font-weight: 600; font-size: var(--fs-small); cursor: pointer;
  }
</style>
